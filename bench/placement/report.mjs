// report.mjs: one run's results as the page a pull request reports (CONTRIBUTING.md, Pull
// requests, item 2: a workload read across placements):
//   node report.mjs [--legacy] <results dir> > report.md      also writes report.json (never replaces it on refusal)
// Exit 0: every comparison of the part complete; 1: one or more without all their placements (no
// bound); 2: refused, nothing read; anything else: report.mjs itself failed.
//
// Refused outright (exit 2), as a failed, misconfigured or altered run could leave:
//   - a results directory without the run's id, plan, schedule, SHA-256s, host or verify verdicts;
//   - a plan that is not usable, or whose SHA-256, pad lists, K, R, turn length, seed or seeded
//     order are not what plan.mjs gives for it;
//   - a probe, request script or expected answer in the results that is not, file for file, what
//     plan.mjs listed when it resolved the plan (plan.mjs's inputs);
//   - a K checked from an A/A read on another CPU model than this run's host;
//   - a plan 2 that reads a class with pads alone where neither side's record has a section of
//     .text aligned beyond 16 bytes (its shuffled class reads such a workload), and a plan 1 with
//     a fixed PR class whose base's kit already has plan 2 or whose base this checkout cannot
//     read (plan.mjs's planOneProblem: fetch the plan's base commit);
//   - a side without its unpadded link's map or its record from that map, a record that is not
//     what the map gives, or a map that shows the side has no reading across placements;
//   - a binary a comparison reads that was not verified against its side's unpadded binary, has
//     no passing layout check or, where either side has a section of .text aligned beyond 16
//     bytes, no second pad's line and map check, or, where the plan shuffles the link order, no
//     line in link-orders.txt with its pad's link seed and no passing layout check of that order;
//   - placements not started one after another in the order run.
// A placement leaves its comparison without a bound when its directory, its counts, its
// placement.txt (the comparison, A and B with the build's SHA-256s, the run, the plan, its place
// in the schedule, started and ended) or its answers' verdict is missing or not this run's, or
// its counts are not pairs 1..R each read once on each side, every count above zero.
//
// A gated part's K is checked by the kit only when plan.mjs was given results to check it from
// (--sized-from). When it was not, report.json's "sized" is null and every reading is followed
// by "K not checked by the kit": a pass at a K nobody checked is not printed as a pass.
//
// What it prints, in cycles a request, user plus kernel, B / A - 1 per pair, a placement's
// statistic the median of its R pairs:
//   every part   each side's input sections of .text aligned beyond 16 bytes and its list of
//                symbols from the first on; the second pads' lines when there are any; every
//                measure across placements (the user and kernel split, user instructions and
//                user L1 instruction-cache misses, as cycles are); every placement
//   pilot        the spread of the placement medians; whether the A/A is eligible to size a run;
//                the models kept and the K the sizing check gives. Its bounds decide nothing.
//   gated        the A/A read twice and whether it resolves; the change's bound and whether the
//                workload meets +1%; the benefit side when the plan declares a reduction
import { createHash } from "node:crypto";
import { existsSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import * as v2 from "./answers.mjs";
import { Refusal, regularBytes, turn, validStartRun } from "./answers.mjs";
import * as historical from "./legacy.mjs";
import { mapText, readMap, record, refusals } from "./map.mjs";
import { seedsText } from "./links.mjs";
import { LINE_PHASES } from "./pads.mjs";
import { DRAWS, eligibility, failing, LIMIT, SEED, sizeByRule } from "./pilot.mjs";
import { binaryDigests, checkedCounts, placementName, placementOrderError, placementRecord, unexpectedPlacements, verificationRecord } from "./placement-record.mjs";
import { EVENTS, inputs, K_MAX, K_MIN, planOneProblem, PR_PLACEMENTS, problems, quote, resolve, setup } from "./plan.mjs";
import { answerProof, checkGetInputs, checkScript } from "./request.mjs";
import { lines as scheduleLines, sides } from "./schedule.mjs";
import { checkTurn } from "./workers.mjs";
import { across, block, margin, MARGIN, marginLabel, median, ord, pct, phaseEffect, placement, resolution, shadowCurtailment, win } from "./stats.mjs";

const COLUMNS = `pair,version,requests,${EVENTS.replace(/[^A-Za-z0-9,]/g, "_")}`;
const MEASURES = {
  "cycles, user and kernel": (r) => (r.cycles_u + r.cycles_k) / r.requests,
  "cycles, user": (r) => r.cycles_u / r.requests,
  "cycles, kernel": (r) => r.cycles_k / r.requests,
  "instructions, user": (r) => r.instructions_u / r.requests,
  "L1 instruction-cache misses, user": (r) => r.icache_u / r.requests,
};
const GATE = "cycles, user and kernel";
const fmt = (x) => (x == null || !Number.isFinite(x) ? "-" : pct(x));
const width = (x) => fmt(x).replace(/^\+/, ""); // a standard deviation has no sign
const p3 = (x) => (x == null || !Number.isFinite(x) ? "-" : x < 0.001 ? x.toExponential(1) : x.toFixed(3));
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const phaseReview = ["the maintainer approved this reading", "the whole plan was published before its first turn", "no prior binding reading of this comparison missed"];

function readPairs(bytes, workerCpus, dir, placement, reader) {
  const [header, ...rest] = reader.recordText("counts CSV", bytes).trim().split(/\r?\n/);
  if (header !== (workerCpus ? COLUMNS + ",workers_sha256" : COLUMNS)) throw new Error("not this kit's counts CSV");
  const rows = rest.map((l, i) => {
    const [pair, version, ...v] = l.split(",");
    if (workerCpus) {
      const expected = Math.floor(i / 2) + 1;
      const baseFirst = expected % 2 === 1;
      if (pair !== String(expected) || version !== ((i % 2 === 0) === baseFirst ? "base" : "head"))
        throw new Error("two-worker turns out of order");
      const log = regularBytes(join(dir, `turn-${pair}-${version}.perf.tools.log`));
      if (v.pop() !== hash(log)) throw new Error("worker observations do not match the sealed turn");
      checkTurn(log, workerCpus.join(","), `${placement} ${pair} ${version}`, Number(v[0]), reader);
    }
    const n = v.map(Number);
    // A count of zero is a counter that counted nothing, not a turn that cost nothing.
    if (n.length !== 5 || n.some((x) => !Number.isFinite(x) || x <= 0)) throw new Error(`unusable row ${l}`);
    return { pair, version, requests: n[0], cycles_u: n[1], cycles_k: n[2], instructions_u: n[3], icache_u: n[4] };
  });
  return [...new Set(rows.map((r) => r.pair))].map((pair) => {
    const one = (v) => {
      const r = rows.filter((x) => x.pair === pair && x.version === v);
      if (r.length !== 1) throw new Error(`pair ${pair} ${v}: ${r.length} rows`);
      return r[0];
    };
    return { pair, base: one("base"), head: one("head") };
  });
}

const dryWarning = "**DRY RUN: a test of the scripts, read for nothing. No figure below is a measurement of anything.**";

function sizingLine(run) {
  const { K, dry } = run;
  const fixedSize = run.retry ? `K = ${K} is the retry size for PR class ${run.fixedK} (class K = ${PR_PLACEMENTS[run.fixedK]}).` : `K = ${K} is fixed by the declared PR class ${run.fixedK}; there is no separate pilot.`;
  return dry ? `K = ${K} is the dry run's, not one the plan declares or the sizing check passed.` : run.fixedK ? `${fixedSize} The same-run A/A still has to resolve.` : run.sized ? `K = ${K} is ${run.declaredK === "pilot" ? "the smallest at which the sizing check passes" : `the plan's number (which it says was sized from: ${run.sizedFrom}), checked at that K itself`} from run ${run.sized.from}: ${run.sized.counts.map((m) => `${m.model} ${m.failing} failing draws of ${DRAWS}`).join(", ")}, against at most ${LIMIT}.` : `K = ${K} is the plan's number, which the plan says was sized from: ${run.sizedFrom}. **The kit did not check it**: plan.mjs was given no results to check it from (--sized-from), so whether this K meets the sizing rule is the author's to show, and each reading below says so.`;
}

// The Run paragraph, as the report writes it and as the record check reads it back.
// `run` needs runId, planSha, inputs, base, head, hostId, part, K, R, P, rank, lowerRank, seconds,
// seed and balancedPhase. A change to this text refuses saved sealed-v2 pages written before it.
function runLine(run, plan) {
  const { part, K, R, balancedPhase } = run, unit = balancedPhase ? "block" : "placement";
  return `Run ${run.runId}, plan sha256 ${run.planSha}, inputs sha256 ${run.inputs.sha256} (the ${run.inputs.files} files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base ${run.base}${part === "gated" ? `, head ${run.head}` : ""}; CPU ${run.hostId.model ?? "?"}, kernel ${run.hostId.kernel ?? "?"}. K = ${K} ${balancedPhase ? `blocks (${run.P.length} placements per comparison)` : "placements"}, R = ${R} recorded pairs in each${balancedPhase ? " placement" : ""} after one that is not, ${run.seconds} s turns of \`wrk -t${plan.load.threads} -c${plan.load.connections}\`, every turn on a freshly started binary, the order drawn from seed ${run.seed}. ${balancedPhase ? "Figures are per request. For each repetition, average each side's costs over its four phases before taking B / A - 1; a block's statistic is the median of those changes" : "Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs"}; the bound is the ${ord(run.rank)} smallest of the ${K} ${unit} medians and the lower bound the ${ord(run.lowerRank)}. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.`;
}

// Only v2 has these identity checks. Other parts have their own UUIDs.
function checkRunRecords(dir, runId, saved, resolved, verified, run, plan) {
  const optional = file => {
    try { return v2.recordText(join(dir, file)); }
    catch (e) { if (e.code !== "ENOENT") throw e; }
  };
  const invalid = file => { throw new Refusal(`${file}: invalid sealed-v2 run identity`); };
  const checkDry = (file, dry) => {
    if (dry !== Boolean(resolved.dry)) throw new Refusal(`${file} and the plan disagree on whether this is a dry run`);
  };
  const references = (file, sized, phase, retry) => {
    for (const [record, key] of [[sized, "from"], [phase, "run"], [retry, "run"]])
      if (record != null && !validStartRun(record[key])) invalid(file);
    if (sized == null) return;
    const { models, counts } = sized;
    if (sized.from === runId || resolved.part !== "gated" || resolved.dry || resolved.fixedK ||
        sized.K !== resolved.K || sized.balancedPhase !== resolved.balancedPhase ||
        typeof sized.model !== "string" || !sized.model.trim() ||
        !(same(models, ["normal", "smoothed"]) || same(models, ["smoothed"])) ||
        !Array.isArray(counts) || counts.length !== models.length ||
        counts.some((c, i) => c?.model !== models[i] || c.rank !== resolved.rank ||
          !Number.isInteger(c.failing) || c.failing < 0 || c.failing > LIMIT))
      throw new Refusal(`${file}: no usable sizing record from a separate A/A for K = ${resolved.K}`);
  };
  references("plan/resolved.json", saved.sized, saved.phaseAdmission, saved.retryAdmission);
  if (saved.declaredK !== resolved.declaredK || saved.sizedFrom !== resolved.sizedFrom || saved.sized === undefined)
    invalid("plan/resolved.json");
  const report = optional("report.json");
  if (report !== undefined) {
    let r;
    try { r = v2.parseRecord(report, "report.json"); } catch { invalid("report.json"); }
    const refusal = r?.exit === 2 && Array.isArray(r.refused) && r.run === undefined;
    if (!refusal && r?.run !== runId) invalid("report.json");
    if (!refusal || r.dry !== undefined) checkDry("report.json", r.dry);
    references("report.json", r.sized, r.phaseAdmission, r.gated?.retryAdmission);
    if (!refusal) {
      if (r.K !== resolved.K || r.sizedFrom !== resolved.sizedFrom || r.part !== resolved.part ||
          !isDeepStrictEqual(r.sized, resolved.part === "gated" ? saved.sized : undefined) ||
          r.gated?.fixedK !== resolved.fixedK) invalid("report.json");
      for (const word of [r.gated?.reading, r.gated?.win]) {
        if (word !== undefined && word !== "not read" &&
            (typeof word !== "string" || word.endsWith("; K not checked by the kit") !== (!saved.sized && !resolved.fixedK)))
          invalid("report.json");
      }
    }
  }
  const host = optional("host.txt"), progress = optional("progress.log");
  if (host !== undefined) {
    const lines = host.split("\n");
    if (lines.pop() !== "") invalid("host.txt");
    const dry = lines.at(-1) === "DRY RUN: read for nothing";
    checkDry("host.txt", dry);
    if (dry) lines.pop();
    if (lines.pop() !== `run ${runId}` || lines.some(line => /^(run |DRY RUN:)/.test(line))) invalid("host.txt");
    const plans = lines.filter(line => line.startsWith("plan "));
    const unit = resolved.balancedPhase ? `balanced-phase blocks (${resolved.P.length} placements per comparison)` : "placements";
    if (plans.length && (plans.length !== 1 || !plans[0].startsWith(`plan ${saved.plan}, inputs ${saved.inputs}: part ${resolved.part}, workload ${resolved.workload}, K=${resolved.K} ${unit}, `)))
      invalid("host.txt");
  }
  const shell = optional("plan/resolved.sh"), built = optional("built-for.txt"), page = optional("report.md");
  if (shell !== undefined) {
    const lines = shell.split("\n");
    const markers = lines.filter(l => l.startsWith("DRY="));
    if (markers.length !== 1 || !/^DRY='[01]'$/.test(markers[0])) invalid("plan/resolved.sh");
    checkDry("plan/resolved.sh", markers[0] === "DRY='1'");
    for (const [key, value] of [["SIZED_MODEL", saved.sized?.model ?? ""], ["K", resolved.K]]) {
      if (!same(lines.filter(l => l.startsWith(key + "=")), [key + "=" + quote(value)])) invalid("plan/resolved.sh");
    }
  }
  if (built !== undefined && built !== `plan ${saved.plan} inputs ${saved.inputs} part ${resolved.part} workload ${resolved.workload} K ${resolved.K} dry ${resolved.dry ? 1 : 0}\n`)
    invalid("built-for.txt");
  // run.sh opens the Markdown output before invoking this reader, so an empty page or other
  // free text is not a report. A page is held to the run when it names this run, opens with a
  // Markdown heading other than a refusal's, or has a line that opens with `Run` and a run ID
  // (in a list or quote too, the ID on the same line or the next, however the rest is spaced or
  // wrapped). It must then have exactly one such line, the kit's own Run paragraph, standing
  // between blank lines, so no K or bound stated in or beside it, or in a second one, can differ.
  // A plan's declared text or a sizing citation inside another line is not a Run statement.
  const lines = page?.split("\n") ?? [];
  // Counted on the page with every line ending as \n, emphasis and code marks taken out and each
  // line's leading quote, list, number, heading and table markers taken off, so a statement in
  // any of them, wrapped or not, counts like any other. Other prose on the page is not checked.
  const bare = page?.replace(/[*_~`]/g, "").split(/\r\n?|\n/).map(line => line.replace(/^[ \t]*(?:(?:>|[-+]|\d+[.)]|#{1,6}|\|)[ \t]*)*/, "")).join("\n");
  const runs = bare?.match(/(?:^|\n)Run\s+\S*?[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi)?.length ?? 0;
  if (page !== undefined && (page.includes(runId) || /^\s*# (?!Refused:)/.test(page) || runs)) {
    checkDry("report.md", lines[2] === dryWarning);
    if (runs !== 1 || !page.includes(`\n\n${runLine(run, plan)}\n\n`)) invalid("report.md");
    if (resolved.part === "gated" && !same(lines.filter(line => /^\s*K = /.test(line)), [sizingLine(saved)]))
      invalid("report.md");
  }
  if (progress !== undefined) {
    const [first, ...rest] = progress.split("\n");
    const summaries = rest.filter(line => line.startsWith("verify:"));
    if (summaries.length && !same(summaries, [v2.verificationSummary(verified)]))
      invalid("progress.log");
    const prefix = `== run ${runId}: ${saved.part} ${saved.workload}, plan ${saved.plan}; verify start `;
    if (!rest.length || !first.startsWith(prefix) || !/^(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d$/.test(first.slice(prefix.length)) ||
        rest.some(line => line.startsWith("==") && !line.startsWith("== turns start "))) invalid("progress.log");
  }
}

// New exact-304 measurements retain the same raw log and CSV as other turns.
// Re-derive the CSV from the expected one warm pair and every counted turn.
export function replay304Counts(raw, csv, R) {
  const [prefix, ...blocks] = raw.toString("latin1").split(/^## pair /m);
  if (prefix !== "" || blocks.length !== 2 * (R + 1)) throw new Error("the 304 raw log is missing its exact set of turns");
  const rows = [COLUMNS];
  for (const [i, block] of blocks.entries()) {
    const pair = Math.floor(i / 2), kept = pair !== 0;
    const baseFirst = !kept || pair % 2 === 1;
    const version = (i % 2 === 0) === baseFirst ? "base" : "head";
    const label = `${kept ? pair : "w1"} ${version}`;
    if (!block.startsWith(`${label}\n`)) throw new Error("the 304 raw log has a turn out of order");
    const bytes = Buffer.from(block.slice(label.length + 1), "latin1");
    // The log joins the tools' bytes; turn reads the RESULT and counter lines
    // separately and checks full reply accounting and counter running time.
    const check = turn(bytes, bytes, EVENTS, `saved 304 turn ${label}`);
    if (kept) rows.push(`${pair},${version},${check.requests},${check.values.join(",")}`);
  }
  if (!csv.equals(Buffer.from(`${rows.join("\n")}\n`))) throw new Error("the 304 raw turns do not reproduce the saved counts CSV");
}

/** A results directory as run.sh left it: { refused: [why] } or the run with its placements. */
export function read(dir, { legacy = false } = {}) {
  const refused = [];
  const need = ["run-id", "schedule.txt", "sha256.txt", "host-id.txt", join("plan", "plan.json"), join("plan", "resolved.json"), join("plan", "request.lua"), join("verify", "verdicts.txt")];
  const missing = need.filter((f) => !existsSync(join(dir, f)));
  if (missing.length) return { refused: [`no ${missing.join(", ")} in the results: not a complete record of a run`] };
  const reader = legacy === true ? historical : v2;
  const { recordText, recordJson, parseRecord, replayStarts, checkedPlacement, runIdPattern } = reader;
  let runId;
  if (reader === historical) {
    runId = recordText(join(dir, "run-id")).trim();
    if (!runIdPattern.test(runId)) return { refused: ["--legacy accepts only bare or sealed-v1 run IDs, never sealed-v2"] };
    console.error("--legacy: using main's legacy checks (fe86a7594f), gaps included");
  } else {
    try { runId = v2.v2Run(dir); } catch (e) { return { refused: [e.message] }; }
  }
  const text = (f) => recordText(join(dir, f));
  const bytes = regularBytes(join(dir, "plan", "plan.json")), planSha = createHash("sha256").update(bytes).digest("hex");
  let plan, saved;
  try {
    plan = recordJson("plan/plan.json", bytes);
    saved = recordJson(join(dir, "plan", "resolved.json"));
  } catch (e) { return { refused: [`the results' plan is not JSON: ${e.message}`] }; }
  if (reader === v2 && (!saved || typeof saved !== "object" || Array.isArray(saved))) return { refused: ["invalid plan/resolved.json"] };
  const bad = problems(plan, { historical: reader === historical });
  if (bad.length) return { refused: bad.map((x) => `plan.json: ${x}`) };
  const newer = planOneProblem(plan, { replay: true });
  if (newer) return { refused: [`plan.json: ${newer}`] };
  if (saved.plan !== planSha) refused.push(`resolved.json was written for plan ${saved.plan}, not the results' plan.json (${planSha})`);
  // What the plan names by path, as the results hold it, against the list plan.mjs resolved.
  const expect = join(dir, "plan", "expect.txt");
  let list, script;
  try {
    script = regularBytes(join(dir, "plan", "request.lua"));
    list = inputs(join(dir, "probe"), script, existsSync(expect) ? expect : null);
  } catch (e) { return { refused: [...refused, e.message] }; }
  if (list.sha256 !== saved.inputs) refused.push(`the results' probe, request script and expected answer are not the files plan.mjs resolved (inputs sha256 ${list.sha256}, resolved ${saved.inputs})`);
  const hostLines = text("host-id.txt").replace(/\n$/, "").split("\n");
  const hostId = Object.fromEntries(hostLines.map(l => [l.split(" ")[0], l.slice(l.indexOf(" ") + 1).trim()]));
  if (reader === v2) {
    if (hostLines.some(l => !/^\S+ /.test(l)) || Object.keys(hostId).length !== hostLines.length)
      refused.push("host-id.txt: malformed or duplicate host key");
    const { split, cpuModel } = plan.host;
    if (!hostId.model || (cpuModel && !(split ? hostId.model === cpuModel : hostId.model.includes(cpuModel))))
      refused.push("host-id.txt: missing CPU model or not the model the plan requires");
  }
  if (saved.sized && saved.sized.model !== hostId.model) refused.push(`K was checked from an A/A read on "${saved.sized.model}", and this run's host is "${hostId.model}": an A/A sizes a run on its own setup`);
  const markedAnswers = runId.startsWith("sealed-");
  const dry = saved.dry ?? null;
  if (existsSync(join(dir, "DRYRUN")) !== Boolean(dry)) refused.push("the results and their plan do not agree on whether this is a dry run");
  let r;
  try { r = resolve(plan, saved.part, saved.workload, { K: saved.declaredK === "pilot" ? saved.sized?.K : undefined, dry }); } catch (e) { return { refused: [...refused, `plan.mjs gives no run for the results' plan: ${e.message}`] }; }
  for (const k of ["K", "R", "seconds", "seed", "P", "Q", "schedule", "workerCpus", "balancedPhase", "phaseFrom", "fixedK", "margin", "retry", "linkOrder", "linkSeeds", "padsAlone"]) if (!same(r[k], saved[k])) refused.push(`resolved.json's ${k} is not what plan.mjs gives for the plan`);
  if (r.workerCpus && !markedAnswers) refused.push("two workers require sealed placement counts");
  if (r.fixedK && saved.sized != null) refused.push("a fixed PR class does not have a pilot sizing record");
  const retry = saved.retryAdmission;
  if (r.retry && !dry) {
    if (!retry || typeof retry.run !== "string" || !runIdPattern.test(retry.run) || retry.run === runId ||
        typeof retry.report !== "string" || !/^[0-9a-f]{64}$/.test(retry.report)) refused.push("no usable first report digest for the fixed-class retry");
  } else if (retry !== undefined) refused.push("only a non-dry fixed-class retry names a first report digest");
  if (text("schedule.txt") !== scheduleLines(r.schedule)) refused.push(`schedule.txt is not the seeded order of ${r.part} ${r.workload}, K = ${r.K}, seed ${r.seed}`);
  const { part, workload: W, K, R, P, Q, balancedPhase } = r, count = P.length;
  if (balancedPhase && !dry) {
    const a = saved.phaseAdmission;
    if (a?.run === runId || a?.plan === planSha) refused.push("balanced-phase admission cites the run itself or its own plan");
    else if (!a || a.record !== r.phaseFrom || !Number.isFinite(a.explained) || a.explained < 0.5 || a.explained > 1 || a.eligible !== true || a.noSizeThrough !== K_MAX ||
        !Array.isArray(a.counts) || a.counts.length !== 16 || a.counts.some((n) => !Number.isInteger(n) || n < 3) ||
        typeof a.cpuModel !== "string" || !a.cpuModel || typeof a.run !== "string" || !runIdPattern.test(a.run) ||
        typeof a.plan !== "string" || !/^[0-9a-f]{64}$/.test(a.plan)) refused.push("no usable ordinary pilot admission for the declared phaseFrom record");
    else if (a.cpuModel !== hostId.model) refused.push(`the qualifying ordinary pilot was read on '${a.cpuModel}', not this run's CPU model '${hostId.model}'`);
    if (part === "gated" && (saved.sized?.K !== K || saved.sized.balancedPhase !== true)) refused.push("a balanced-phase gated run needs a K checked from a balanced-phase A/A");
  }
  const workload = plan.workloads.find((x) => x.name === W);
  const used = new Set();
  for (const c of r.comparisons) for (let i = 1; i <= count; i++) for (const b of sides(c, i, P, Q, balancedPhase)) used.add(b);
  let wire, proof, expected;
  try {
    wire = checkScript(workload.request, script);
    if (reader === v2 && wire && saved.status !== workload.status) throw new Error("resolved.json status differs from the planned status");
    if (!wire && markedAnswers) checkGetInputs(workload, workload.request.path, saved.status,
      regularBytes(join(dir, "plan", "headers.txt")), regularBytes(join(dir, "plan", "mask.json")));
    proof = markedAnswers ? answerProof(workload) : wire;
    replayStarts(dir, workload, wire, markedAnswers ? runId : undefined, used.size);
    if ((wire || markedAnswers) && workload.expect) expected = regularBytes(expect);
  } catch (e) { return { refused: [...refused, `${W}: ${e.message}`] }; }
  const sealedAnswers = Boolean(wire || markedAnswers);

  // Each side's record of code aligned beyond 16 bytes, from its unpadded link's map.
  const records = {};
  for (const side of r.sides) {
    const m = join(dir, "maps", `${side}.map.gz`), rec = join(dir, `record-${side}.json`);
    if (!existsSync(m) || !existsSync(rec)) { refused.push(`${side}: no unpadded map or no record from it; a run without that record has no reading across placements`); continue; }
    const map = readMap(mapText(regularBytes(m)));
    records[side] = record(map);
    if (!same(records[side], recordJson(rec))) refused.push(`${side}: record-${side}.json is not what its map gives`);
    for (const why of refusals(map)) refused.push(`${side} has no reading across placements: ${why}`);
  }
  const second = Object.values(records).some((x) => x.aligned.length > 0);
  // A plan 2 reads a class of pads alone only for a side with code aligned beyond 16 bytes.
  if (r.padsAlone && Object.keys(records).length === r.sides.length && !second) refused.push(`plan.json is a plan 2 and reads ${r.fixedK} with pads alone, which it may only where a side has an input section of .text aligned beyond 16 bytes, and neither side's record has one: ${r.fixedK}-shuffled reads this workload`);
  const secondPads = new Map();
  if (second) {
    if (!existsSync(join(dir, "second-pads.txt"))) refused.push("a side has a section aligned beyond 16 bytes and the results have no second-pads.txt");
    else for (const l of text("second-pads.txt").trim().split("\n")) {
      const m = /^(\S+): first pad (\d+) \(mod 64: (\d+)\), second pad (16|32|48|64), \.data at (0x[0-9a-f]+);/.exec(l);
      if (m) secondPads.set(m[1], { pad: +m[2], second: +m[4], data: m[5], line: l });
    }
  }
  // A shuffled link order: each placement's link seed as build.sh recorded it, against the plan's.
  const linkSeedOf = new Map(r.linkSeeds ?? []), linked = new Map();
  if (r.linkOrder) {
    if (!existsSync(join(dir, "link-orders.txt"))) refused.push("the plan shuffles the link order and the results have no link-orders.txt");
    else for (const l of text("link-orders.txt").trim().split("\n")) {
      const m = /^(\S+-p(\d+)) (\d+)$/.exec(l);
      if (m && linkSeedOf.get(Number(m[2])) === Number(m[3]) && !linked.has(m[1])) linked.set(m[1], Number(m[3]));
      else refused.push(`link-orders.txt: "${l.slice(0, 80)}" is not a placement with its pad's link seed`);
    }
  }
  let shas;
  try { shas = binaryDigests(dir, reader); } catch (e) { return { refused: [...refused, e.message] }; }
  const verified = new Map(), verdicts = text(join("verify", "verdicts.txt"));
  const rows = verdicts.split("\n"), end = rows.pop(), pending = new Set(rows);
  if (reader === v2 && (end !== "" || pending.size !== rows.length))
    refused.push("verify/verdicts.txt: duplicate or unterminated verification");
  if (reader === historical) for (const l of verdicts.trim().split("\n")) {
    const m = /^(\S+) as (\S+): answers: same;/.exec(l);
    if (m) verified.set(m[1], m[2]);
  }
  const check = (file, want) => {
    if (!existsSync(join(dir, file))) return false;
    const lines = text(file).split("\n");
    const j = lines.find(l => l.startsWith("JSON "));
    if (reader === v2 && (lines.at(-1) !== "" || !j || lines.at(-2) !== j ||
        lines.filter(l => l.startsWith("JSON ")).length !== 1)) return false;
    try { const o = parseRecord(j.slice(5), file); return o.ok === true && Object.entries(want).every(([k, v]) => o[k] === v); } catch { return false; }
  };
  try { if (reader === v2) checkRunRecords(dir, runId, saved, r, used.size, { ...r, runId, planSha, inputs: list, hostId }, plan); }
  catch (e) { return { refused: [...refused, e.message] }; }
  for (const b of used) {
    const side = b.replace(/-p\d+$/, ""), pad = Number(b.replace(/^.*-p/, ""));
    if (!shas.has(b)) { refused.push(`${b}: not in sha256.txt`); continue; }
    if (reader === historical && verified.get(b) !== side) refused.push(`${b}: not verified to answer as its unpadded binary (verify/verdicts.txt)`);
    if (sealedAnswers) try {
      const h = verificationRecord(dir, b, W, proof, shas, markedAnswers ? runId : null, workload.status, reader, workload.mask);
      if (reader === v2 && !pending.delete(`${b} as ${side}: answers: same; ${h.bodies.line}`))
        refused.push(`${b}: not verified to answer as its unpadded binary (verify/verdicts.txt)`);
    } catch (e) { refused.push(`${b}: ${e.message}`); }
    if (r.linkOrder && linked.get(b) !== linkSeedOf.get(pad)) refused.push(`${b}: not linked with its pad's link seed (link-orders.txt)`);
    if (!check(join("layout", `${b}.txt`), { pad, second, ...(r.linkOrder && { shuffle: linkSeedOf.get(pad) }) })) refused.push(`${b}: no passing layout check for a pad of ${pad} bytes${r.linkOrder ? ` in the shuffled order of link seed ${linkSeedOf.get(pad)}` : ""} (layout/${b}.txt)`);
    if (second && !(secondPads.get(b)?.pad === pad && check(join("layout", `${b}-map.txt`), { pad, second: secondPads.get(b).second }))) refused.push(`${b}: no second pad's line with a passing map check (second-pads.txt, layout/${b}-map.txt)`);
  }
  if (reader === v2 && pending.size) refused.push("verify/verdicts.txt: unexpected verification");
  if (refused.length) return { refused };

  const seqOf = new Map(r.schedule.map((s) => [`${s.comparison} ${s.i}`, s.seq]));
  const results = {}, times = [];
  for (const c of r.comparisons) {
    const placements = [], why = [], cdir = join(dir, c);
    for (const x of unexpectedPlacements(cdir, count)) why.push(`${x}: not a placement of the plan`);
    for (let i = 1; i <= count; i++) {
      const name = placementName(i), p = join(cdir, name), seq = seqOf.get(`${c} ${i}`);
      const gone = ["placement.txt", `counts-${W}.csv`, join("answers", "verdict.txt")].filter((f) => !existsSync(join(p, f)));
      if (gone.length) { why.push(`${name}: no ${gone.join(", ")}`); continue; }
      let receipt;
      try { receipt = placementRecord(p, { comparison: c, i, seq }, r, { run: runId, plan: planSha, shas, sealed: markedAnswers }, reader); }
      catch (e) { why.push(`${name}: ${e.message}`); continue; }
      const { A, B, bytes: recordBytes, started } = receipt;
      if (!sealedAnswers && !/^answers: (same|differ only as the plan's expected difference says)\s*$/.test(recordText(join(p, "answers", "verdict.txt")))) { why.push(`${name}: its two binaries' answers were not compared and passed`); continue; }
      if (sealedAnswers) try {
        checkedPlacement(join(p, "answers"), W, proof, c === `change-${W}` ? expected : null, receipt, workload.status, workload.mask);
      } catch (e) { why.push(`${name}: ${e.message}`); continue; }
      let pairs, csvHash;
      const capture = part === "pilot" && !balancedPhase;
      try {
        const file = join(p, `counts-${W}.csv`), csv = markedAnswers ? checkedCounts(file, receipt) : regularBytes(file);
        pairs = readPairs(csv, r.workerCpus, p, receipt.placement, reader);
        if (wire && workload.status === 304) replay304Counts(regularBytes(join(p, `raw-${W}.log`)), csv, R);
        if (capture) csvHash = hash(csv);
      } catch (e) { why.push(`${name}: ${e.message}`); continue; }
      if (pairs.length !== R || pairs.some((x, j) => x.pair !== String(j + 1))) { why.push(`${name}: pairs ${pairs.map((x) => x.pair).join(",") || "none"}, not 1..${R}`); continue; }
      times.push(receipt);
      const costs = Object.fromEntries(Object.entries(MEASURES).map(([m, f]) => [m, [pairs.map((x) => f(x.base)), pairs.map((x) => f(x.head))]]));
      const stats = Object.fromEntries(Object.entries(costs).map(([m, cost]) => [m, placement(...cost)]));
      placements.push({ i, seq, A, B, started, requests: pairs.reduce((s, x) => s + x.base.requests + x.head.requests, 0), stats, ...(balancedPhase || reader === v2 ? { costs } : {}), ...(capture ? { recordHashes: [hash(recordBytes), csvHash] } : {}) });
    }
    const observations = balancedPhase ? readBlocks(placements, K, why) : placements;
    results[c] = { complete: observations.length === K && why.length === 0, why, placements, observations };
  }
  const order = placementOrderError(times);
  if (order) return { refused: [order] };
  return { ...r, plan, planSha, inputs: list, setup: setup(plan, workload), wire, sealedAnswers, runId, hostId, records, second, secondPads, results, sized: saved.sized ?? null, phaseAdmission: saved.phaseAdmission, retryAdmission: retry };
}

const padPhase = (binary) => Number(binary.split("-p").at(-1)) % 64;

function readBlocks(placements, K, why) {
  const byIndex = new Map(placements.map((p) => [p.i, p])), blocks = [];
  for (let i = 1; i <= K; i++) {
    const ids = LINE_PHASES.map((_, j) => 4 * (i - 1) + j + 1), missing = ids.filter((j) => !byIndex.has(j));
    if (missing.length) { why.push(`block ${i}: incomplete (missing valid placements ${missing.join(", ")})`); continue; }
    const four = ids.map((j) => byIndex.get(j));
    const stats = Object.fromEntries(Object.keys(MEASURES).map((m) => [m, block(four.map((p) => p.costs[m]))]));
    const phases = LINE_PHASES.map((phase) => {
      const a = four.find((p) => padPhase(p.A) === phase), b = four.find((p) => padPhase(p.B) === phase);
      return Object.fromEntries(Object.keys(MEASURES).map((m) => [m, placement(a.costs[m][0], b.costs[m][1])]));
    });
    blocks.push({ i, seq: Math.min(...four.map((p) => p.seq)), placements: ids, stats, phases });
  }
  return blocks;
}

/** A comparison across observations in one measure, in both directions; no bound when incomplete. */
function phaseFigures(blocks) {
  return LINE_PHASES.map((phase, j) => ({ phase, measures: Object.fromEntries(Object.keys(MEASURES).map((m) => {
    const rows = blocks.map((b) => b.phases[j][m]), changes = rows.map((x) => x.median);
    return [m, { a: median(rows.map((x) => x.a)), b: median(rows.map((x) => x.b)), median: median(changes), min: Math.min(...changes), max: Math.max(...changes) }];
  })) }));
}

function reading(r, m) {
  const a = across(r.observations.map((p) => p.stats[m].median)), s = across(r.observations.map((p) => p.stats[m].swapped));
  if (!r.complete) for (const x of [a, s]) { x.bound = null; x.lower = null; }
  return { recorded: a, swapped: s };
}

/**
 * What an A/A sizes (docs/design.md#choice-placement-runs, "How many placements"): dir is the results of a
 * pilot, or of a gated run for its A/A. With K, the check at that K itself; without, the smallest
 * K the pads allow at which it passes. ok: the A/A is eligible and the check passes at K.
 */
export function sizing(dir, K, { balancedPhase, legacy } = {}) {
  const refuse = (why) => ({ ok: false, refused: true, lines: ["sizing: these results are refused:", ...why.map((x) => `  ${x}`)] });
  let run;
  try { run = read(dir, { legacy }); } catch (e) { if (e.code !== "ENOTREG" && e.code !== "ELOOP" && !(e instanceof Refusal)) throw e; return refuse([e.message]); }
  if (run.refused) return refuse(run.refused);
  return sizeRun(run, K, balancedPhase);
}

function sizeRun(run, K, balancedPhase) {
  if (balancedPhase !== undefined && Boolean(run.balancedPhase) !== balancedPhase) return { ok: false, refused: true, lines: ["sizing: the A/A used a different reading (individual placements versus balanced-phase blocks)"] };
  const c = run.comparisons[0], r = run.results[c], unit = run.balancedPhase ? "block" : "placement";
  const out = { ok: false, lines: [], K: null, workload: run.workload, R: run.R, plan: run.planSha, inputs: run.inputs, setup: run.setup, model: run.hostId.model, run: run.runId, models: null, counts: null };
  const say = (l) => out.lines.push(l);
  say(`sizing from ${c} of run ${run.runId} (plan ${run.planSha}): ${r.observations.length} of ${run.K} ${unit}s read, R = ${run.R}`);
  if (run.dry) { say("a dry run sizes nothing"); return out; }
  const el = pilotEligibility(r);
  for (const line of eligibilityLines(el, r.complete, unit)) say(line);
  out.models = el.models;
  if (!el.eligible) { say("an A/A that is not eligible sizes nothing"); return out; }
  // In the order of the placements' indices, as size.mjs's readPilot gives them: the smoothed
  // resample draws by position, so the counts are those of the call the Choice names.
  const pilot = pilotMedians(r);
  const count = (cs) => cs.map((m) => `${m.model} ${m.failing} (the ${ord(m.rank)})`).join(", ");
  if (K === undefined) {
    const s = sizeByRule(pilot, el.models, { from: K_MIN, to: K_MAX, each: (t) => process.stderr.write(`sizing: K = ${t.K}: ${count(t.counts)} failing draws of ${DRAWS}, against at most ${LIMIT}\n`) });
    if (s.K == null) { say(`no K from ${K_MIN} to ${K_MAX} has every kept model's count of failing draws at most ${LIMIT} of ${DRAWS}: the workload is not read across placements on this setup at this R`); return out; }
    say(`K = ${s.K}, the smallest from ${K_MIN} to ${K_MAX} at which every kept model's count of failing draws is at most ${LIMIT} of ${DRAWS} (seed ${SEED}): ${count(s.at)}; at the K's before it: ${s.tried.slice(-4, -1).map((t) => `${t.K}: ${count(t.counts)}`).join("; ") || "none"}`);
    return { ...out, ok: true, K: s.K, counts: s.at };
  }
  if (!Number.isInteger(K) || K < K_MIN || K > K_MAX) { say(`K = ${K} is not from ${K_MIN} to ${K_MAX}`); return out; }
  const counts = failing(pilot, el.models, K), ok = counts.every((m) => m.failing <= LIMIT);
  say(`K = ${K}: failing draws of ${DRAWS} (seed ${SEED}) against at most ${LIMIT}: ${count(counts)}: ${ok ? "passes" : "does not pass; the plan takes no K the models do not allow"}`);
  return { ...out, ok, K, counts };
}

const pilotEligibility = (r) => eligibility({ complete: r.complete, medians: [...r.observations].sort((a, b) => a.seq - b.seq).map((p) => p.stats[GATE].median) });
export const eligibilityLines = (el, complete, unit) => [
  `eligible: ${el.eligible ? "yes" : "no"} (every ${unit} read with all its pairs: ${complete ? "yes" : "no"}; lag-1 autocorrelation r1 ${p3(el.lag1.r1)}, p ${p3(el.lag1.p)}; Spearman's correlation with run order rho ${p3(el.spearman.rho)}, p ${p3(el.spearman.p)}; zero inside ${fmt(el.zero.low)} to ${fmt(el.zero.high)}, the ${ord(el.zero.ranks?.[0])} to the ${ord(el.zero.ranks?.[1])} sorted median: ${el.zero.inside ? "yes" : "no"})`,
  `${unit} medians: standard deviation ${width(el.sd)}; Shapiro-Wilk p ${p3(el.shapiroWilk.p)}, Anderson-Darling p ${p3(el.andersonDarling.p)}; models kept: ${el.models.join(" and ")}`,
];
const pilotMedians = (r) => r.observations.map((p) => [p.stats[GATE].median, p.stats[GATE].swapped]); // index order

function ordinaryPilot(dir, legacy) {
  const run = read(dir, { legacy });
  if (run.refused) throw new Error(run.refused.join("; "));
  if (run.part !== "pilot" || run.balancedPhase || run.dry) throw new Error("the phase diagnostic needs an ordinary non-dry pilot");
  const pilot = run.results[run.comparisons[0]];
  if (!pilot.complete) throw new Error("the phase diagnostic needs a complete pilot");
  // Plan and input digests bind what was declared and supplied; the ordered content hashes bind
  // the exact placement receipts and CSVs read, not a saved report or a path to it.
  const record = hash(JSON.stringify(["phase-pilot/v1", run.planSha, run.inputs.sha256, run.runId, run.hostId, pilot.placements.map((p) => p.recordHashes)]));
  return { run, pilot, record };
}

function checkedPhase(pilot) {
  const el = pilotEligibility(pilot);
  if (!el.eligible) throw new Error("phase diagnostic not applicable: the ordinary pilot is not eligible to size K");
  const { K } = sizeByRule(pilotMedians(pilot), el.models, { from: K_MIN, to: K_MAX, stopAfter: LIMIT });
  if (K !== null) throw new Error(`phase diagnostic not applicable: the ordinary pilot sizes K = ${K}`);
  return phaseEffect(pilot.placements.map(({ A, B, stats }) => ({ a: padPhase(A), b: padPhase(B), median: stats[GATE].median })));
}

export function admitPhase(dir, plan, w, inputs, { legacy } = {}) {
  const { run, pilot, record } = ordinaryPilot(dir, legacy);
  if (record !== w.phaseFrom) throw new Error(`ordinary pilot record SHA-256 ${record} does not match phaseFrom ${w.phaseFrom}`);
  if (run.workload !== w.name || run.R !== plan.R) throw new Error(`ordinary pilot has workload ${run.workload}, R = ${run.R}, not ${w.name}, R = ${plan.R}`);
  const prior = run.plan, p = prior.workloads.find((x) => x.name === w.name);
  const mine = { ...setup(plan, w), base: plan.base, status: w.status, toolchain: plan.probe.toolchain, tree: plan.probe.tree, binary: plan.probe.binary, cpus: plan.host.cpus, placementSeconds: plan.placementSeconds };
  const theirs = { ...run.setup, base: prior.base, status: p.status, toolchain: prior.probe.toolchain, tree: prior.probe.tree, binary: prior.probe.binary, cpus: prior.host.cpus, placementSeconds: prior.placementSeconds };
  const different = Object.keys(mine).filter((k) => !same(mine[k], theirs[k]));
  const less = (list) => list.text.replace(/^.*  plan\/expect\.txt\n/m, "");
  if (less(inputs) !== less(run.inputs)) different.push("probe or request script");
  const cpuModel = run.hostId.model;
  if (!cpuModel || (plan.host.cpuModel && !cpuModel.includes(plan.host.cpuModel))) different.push("CPU model");
  if (different.length) throw new Error(`ordinary pilot was read on a different setup: ${different.join(", ")}`);
  const { counts, explained, followsPhase } = checkedPhase(pilot);
  if (!followsPhase) throw new Error("ordinary pilot does not meet the positive line-phase screen (at least three placements per cell and at least 50% of squared error explained)");
  return { record, run: run.runId, plan: run.planSha, cpuModel, eligible: true, noSizeThrough: K_MAX, counts, explained };
}

const section = (s) => (s.archive ? `${s.archive}(${s.member})` : s.object);

export function report(dir, { phaseFrom = null, legacy } = {}) {
  const refuse = (why) => ({ exit: 2, json: { exit: 2, refused: why }, md: ["# Refused: these results are not read", "", ...why.map((r) => `- ${r}`), ""].join("\n") });
  let run;
  try { run = read(dir, { legacy }); }
  catch (e) {
    if (e.code === "ENOTREG" || e.code === "ELOOP" || e instanceof Refusal) return refuse([e.message]);
    throw e;
  }
  if (run.refused) return refuse(run.refused);
  const { dry, part, workload: W, K, R, results, plan, balancedPhase } = run, w = plan.workloads.find((x) => x.name === W);
  const reverified = phaseFrom !== null;
  let admission = run.phaseAdmission;
  if (reverified) {
    if (!balancedPhase || dry) return refuse(["--phase-from is only for a non-dry balanced-phase replay"]);
    try { admission = admitPhase(phaseFrom, plan, w, run.inputs, { legacy }); }
    catch (e) { return refuse([`balanced-phase admission could not be re-verified: ${e.message}`]); }
    if (Object.keys(admission).some((k) => !same(admission[k], run.phaseAdmission[k]))) return refuse(["the replayed ordinary pilot does not match the saved admission"]);
  }
  const unit = balancedPhase ? "block" : "placement";
  const out = [`# ${plan.name}: \`${W}\` across ${balancedPhase ? "balanced-phase blocks" : "placements"}, ${part === "pilot" ? "the pilot" : "the gated run"}`, ""];
  if (dry) out.push(dryWarning, "");
  out.push(runLine(run, plan), "");
  if (run.linkOrder) out.push(`Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 ${seedsText(run.linkSeeds).sha256}, and link-orders.txt).`, "");
  // --legacy keeps the page main's legacy reader printed, byte for byte (report.test.mjs).
  else if (run.fixedK && legacy !== true) out.push(`Link order: pads alone. Each placement is its side's link with its pad first${run.second ? " and a second pad" : ""}, every function's neighbours as in the unpadded link${run.padsAlone ? `; a plan 2 reads ${run.fixedK} this way only because a side has code aligned beyond 16 bytes` : run.fixedK && PR_PLACEMENTS[`${run.fixedK}-shuffled`] ? `; a plan 1, declared before ${run.fixedK}-shuffled, keeps the class it declared` : ""}.`, "");
  out.push(`The workload as the plan declares it: ${w.declared}`, "");
  if (run.workerCpus) out.push(`Two per-core workers share CPUs ${run.workerCpus.join(", ")}. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.`, "");
  if (run.wire) out.push(`Answer checks use the generated ${w.request.method ?? "GET"} request: ${run.wire.replies} ${run.wire.replies === 1 ? "reply" : "replies"} in order per connection write (request.lua SHA-256 ${run.wire.script}).`, "");
  if (w.mask.length) out.push(run.wire
    ? "Replay checked the original two-start mask proof at every reply position."
    : run.sealedAnswers ? "Replay checked the original two-start GET mask proof."
    : "The original GET mask check is not replayed; this report reads the saved placement verdicts.", "");
  // A K nothing checked is said in every reading: no bare pass for a K nobody checked.
  const unchecked = run.sized || run.fixedK ? "" : "; K not checked by the kit";
  if (part === "gated") out.push(sizingLine(run), "");
  const json = { exit: 0, name: plan.name, run: run.runId, plan: run.planSha, inputs: run.inputs.sha256, part, workload: W, dry: Boolean(dry), K, sizedFrom: run.sizedFrom, sized: part === "gated" ? run.sized : undefined, R, seed: run.seed, host: run.hostId, base: run.base, head: part === "gated" ? run.head : null, complete: {}, problems: {}, records: run.records, secondPads: [...run.secondPads.values()].map((x) => x.line) };
  if (run.wire) json.wire = run.wire;
  if (run.linkOrder) json.linkOrder = { order: run.linkOrder, seeds: seedsText(run.linkSeeds).sha256 };
  // A shuffled class writes linkOrder under either plan. A plan 1 read with pads alone writes
  // none, as earlier kits did: a fixed-class retry records its first run's report.json digest
  // (admitRetry), which a new field would change.
  if (run.padsAlone) json.linkOrder = { order: "pads alone" };
  if (balancedPhase) {
    json.balancedPhase = true;
    if (admission && !dry) {
      const a = admission;
      json.phaseAdmission = { ...a, reverified, review: phaseReview };
      const how = reverified ? "Admission re-verified by this replay" : "Admission as recorded at resolution (not re-verified by this replay)";
      out.push(`${how}: ordinary pilot ${a.run} (plan SHA-256 ${a.plan}, record SHA-256 ${a.record}) matched this workload, R and setup; eligible, no K through ${a.noSizeThrough}, and ${fmt(a.explained)} of squared prediction error explained by line phase.`,
        `Still for review: ${phaseReview.join("; ")}.`, "");
    }
  }
  for (const c of run.comparisons) {
    json.complete[c] = results[c].complete; json.problems[c] = results[c].why;
    if (!results[c].complete) out.push(`**${c} has no bound** (${results[c].observations.length} of ${K} ${unit}s read; none is rerun, replaced or dropped): ${results[c].why.join("; ")}.`, "");
  }
  const g = Object.fromEntries(run.comparisons.map((c) => [c, reading(results[c], GATE)]));
  const phases = balancedPhase && Object.fromEntries(run.comparisons.map((c) => [c, phaseFigures(results[c].observations)]));
  if (part === "pilot") {
    const c = `pilot-${W}`, a = g[c].recorded, s = g[c].swapped;
    out.push("## The spread", "", `${results[c].observations.length} of ${K} ${unit}s read. ${balancedPhase ? "Block" : "Placement"} medians: median ${fmt(a.median)}, standard deviation ${width(a.sd)} (labels swapped ${width(s.sd)}), lowest ${fmt(a.min)}, highest ${fmt(a.max)}. A pilot is read only for this spread: its bounds (${fmt(a.bound)} as recorded, ${fmt(s.bound)} with the labels swapped) decide nothing.`, "");
    const z = sizeRun(run);
    out.push("## Sizing", "", ...z.lines.map((l) => `- ${l}`), "");
    json.pilot = { median: a.median, sd: a.sd, sdSwapped: s.sd, min: a.min, max: a.max, sizing: { ok: z.ok, K: z.K, models: z.models, counts: z.counts } };
  } else {
    const aa = g[`aa-${W}`], ch = g[`change-${W}`].recorded;
    const threshold = run.margin ?? MARGIN, label = marginLabel(threshold);
    const res = resolution(aa.recorded, aa.swapped, threshold), gate = margin(ch, res, threshold);
    const word = (gate === `meets ${label}` ? "pass" : gate === `misses ${label}` ? "miss" : gate.startsWith("not resolved") ? "not resolved" : "no bound") + unchecked;
    const reads = (t) => w.reads.includes(t), left = "not read by this run: it stays as one build read it, whatever this run reads";
    out.push("## Reading", "", `Each threshold the plan declares for the workload is stated on its own. The margin is ${label} with no floor.`, "",
      `| comparison | ${unit}s | median of medians | bound | lower bound | reading |`, "| --- | ---: | ---: | ---: | ---: | --- |",
      `| aa-${W}, as recorded | ${results[`aa-${W}`].observations.length} of ${K} | ${fmt(aa.recorded.median)} | ${aa.recorded.bound == null ? "none" : pct(aa.recorded.bound)} | ${fmt(aa.recorded.lower)} | |`,
      `| aa-${W}, labels swapped | | ${fmt(aa.swapped.median)} | ${aa.swapped.bound == null ? "none" : pct(aa.swapped.bound)} | ${fmt(aa.swapped.lower)} | A/A: **${res}** |`,
      `| change-${W} | ${results[`change-${W}`].observations.length} of ${K} | ${fmt(ch.median)} | ${ch.bound == null ? "none" : pct(ch.bound)} | ${fmt(ch.lower)} | ${reads("margin") ? `**${gate}${unchecked}**` : "the margin is not read"} |`, "",
      `The A/A's lowest and highest ${unit} median as recorded: ${fmt(aa.recorded.min)} to ${fmt(aa.recorded.max)} (standard deviation ${width(aa.recorded.sd)}); the change's: ${fmt(ch.min)} to ${fmt(ch.max)}.`, "",
      `- The margin, \`${W}\`: ${reads("margin") ? `**${word}** (${gate}).` : `${left}.`}`);
    json.gated = { resolution: res, reads: w.reads, margin: reads("margin") ? gate : "not read", reading: reads("margin") ? word : "not read", aaBound: aa.recorded.bound, aaBoundSwapped: aa.swapped.bound, aaLower: aa.recorded.lower, aaLowerSwapped: aa.swapped.lower, aaMin: aa.recorded.min, aaMax: aa.recorded.max, changeMedian: ch.median, changeBound: ch.bound, recordsSpread: w.recordsSpread };
    if (run.fixedK) {
      const base = results[`change-${W}`];
      const costs = (measure) => median(base.observations.map((p) => p.stats[measure].a));
      const equivalent = base.complete ? threshold * costs(GATE) / costs("cycles, user") : null;
      const aaResult = results[`aa-${W}`], el = pilotEligibility(aaResult);
      json.gated.fixedK = run.fixedK;
      if (run.retry) {
        json.gated.retry = true;
        out.push('- Declare the retry before the first plan\'s first turn. Run it only when the first run is complete and its A/A reads `not resolved`; an incomplete run goes to the maintainer. Keep both reports.');
        if (run.retryAdmission) {
          json.gated.retryAdmission = run.retryAdmission;
          out.push(`- First run ${run.retryAdmission.run}, report SHA-256 ${run.retryAdmission.report} (recorded at resolution; compare with the first report).`);
        }
      }
      json.gated.aaDiagnostics = el;
      out.push("- Same-run A/A pilot diagnostics (not a second gate):", ...eligibilityLines(el, aaResult.complete, unit).map((line) => `  - ${line}`));
      json.gated.threshold = threshold;
      json.gated.userEquivalent = equivalent;
      out.push(equivalent === null ? "- User-cycle equivalent: unavailable without a complete change comparison."
        : `- ${label} of total cycles is ${pct(equivalent)} of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).`);
    }
    const warnPhase = () => {
      if (!balancedPhase) return;
      const over = phases[`change-${W}`].map(({ phase, measures }) => ({ phase, median: measures[GATE].median })).filter((p) => p.median >= MARGIN);
      if (over.length) {
        json.gated.phasesAtOrAboveMargin = over;
        out.push(`- **Phase diagnostic:** the block verdict passes, but these same-phase cycle medians are at or above +1%: ${over.map((p) => `${p.phase} bytes (${fmt(p.median)})`).join(", ")}. This does not change the block verdict or establish a single binary's cost.`);
      }
    };
    const marginPass = reads("margin") && gate === `meets ${label}`;
    if (marginPass) warnPhase();
    if (w.reduction == null) out.push("- A CPU-cost win: the plan declares no reduction for this workload, so none is read.");
    else if (!reads("reduction")) { out.push(`- A CPU-cost win, a smallest worthwhile reduction of ${(100 * w.reduction).toFixed(2)}%: ${left}.`); json.gated.win = "not read"; }
    else {
      const benefit = win(ch, aa.recorded, aa.swapped, w.reduction, threshold);
      out.push(`- A CPU-cost win, a smallest worthwhile reduction of ${(100 * w.reduction).toFixed(2)}%: the change's bound ${fmt(ch.bound)} against ${pct(-w.reduction)}, the A/A's lower bound ${fmt(aa.recorded.lower)} as recorded and ${fmt(aa.swapped.lower)} with the labels swapped: **${benefit}${unchecked}**.`);
      json.gated.win = benefit + unchecked;
      if (!marginPass && benefit === "reduction established") warnPhase();
    }
    const canRecord = res === "resolved";
    out.push(w.recordsSpread
      ? `- The spread: the plan declares that this A/A records a placement spread for the workload. ${canRecord ? `It is complete and resolved, so it gives ${fmt(aa.recorded.min)} to ${fmt(aa.recorded.max)}, which is recorded only by a pull request that changes the Choice.` : "It is not a complete, resolved A/A, so it records none."}`
      : "- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.", "");
    const aaResult = results[`aa-${W}`], changeResult = results[`change-${W}`];
    if (!dry && !balancedPhase && aaResult.complete && changeResult.complete) {
      // The checked schedule puts the comparisons back to back at each index. Look
      // once per index in execution order, not in the saved observations' index order.
      const paired = run.schedule.filter((s) => s.comparison === `aa-${W}`).map(({ i }) => {
        const a = aaResult.observations[i - 1].stats[GATE], c = changeResult.observations[i - 1].stats[GATE];
        return [a.median, a.swapped, c.median];
      });
      const shadow = shadowCurtailment(paired, { rank: run.rank, lowerRank: run.lowerRank, readsMargin: reads("margin"), reduction: reads("reduction") ? w.reduction : null, threshold });
      if (shadow) {
        json.gated.shadowCurtailment = shadow;
        const labels = {
          aaRecordedMargin: "A/A as recorded: resolution", aaSwappedMargin: "A/A labels swapped: resolution", changeMargin: "Change: margin",
          aaRecordedReduction: "A/A as recorded: reduction", aaSwappedReduction: "A/A labels swapped: reduction", changeReduction: "Change: reduction",
        };
        out.push("## Fixed-K curtailment (shadow only)", "",
          `The A/A resolution and declared gate outcomes were fixed after paired placement ${shadow.settledAt} of ${K} (${Object.entries(shadow.outcomes).map(([name, turn]) => `${name}: ${turn}`).join("; ")}) if the remaining placements are valid. All ${K} paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.`, "",
          "| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |",
          "| --- | --- | ---: | --- | --- |",
          ...Object.entries(shadow.checks).map(([name, x]) => `| ${labels[name]} | ${ord(x.rank)} value \`${x.operator} ${x.threshold}\` | ${x.turn} | ${x.holds ? "yes" : "no"} | ${x.verdictSettled ? "yes" : "no"} |`), "");
      }
    }
  }
  for (const c of run.comparisons) {
    const r = results[c];
    out.push(`## ${c}: every measure`, "", "| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |", "| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |");
    json[c] = { measures: {}, placements: r.placements.map((p) => ({ i: p.i, seq: p.seq, A: p.A, B: p.B, requests: p.requests, medians: Object.fromEntries(Object.entries(p.stats).map(([m, x]) => [m, { a: x.a, b: x.b, median: x.median, swapped: x.swapped, min: x.min, max: x.max }])) })) };
    for (const m of Object.keys(MEASURES)) {
      const { recorded: a, swapped: s } = reading(r, m);
      out.push(`| ${m} | ${fmt(a.median)} | ${fmt(a.bound)} | ${fmt(a.lower)} | ${fmt(a.min)} to ${fmt(a.max)} | ${fmt(s.median)} | ${fmt(s.bound)} | ${fmt(s.lower)} |`);
      json[c].measures[m] = { recorded: a, swapped: s };
    }
    if (balancedPhase) {
      const blocks = [...r.observations].sort((a, b) => a.seq - b.seq);
      json[c].blocks = blocks.map(({ i, seq, placements, stats }) => ({ i, seq, placements, stats }));
      out.push("", "| first seq | block | placements | A cycles a request | B cycles a request | median change |", "| ---: | ---: | --- | ---: | ---: | ---: |");
      for (const { i, seq, placements, stats } of blocks) {
        const t = stats[GATE];
        out.push(`| ${seq} | ${i} | ${placements.join(", ")} | ${p3(t.a)} | ${p3(t.b)} | ${fmt(t.median)} |`);
      }
      out.push("", "Same pad phase on both sides, matching repetitions within each complete block (diagnostic only; no phase decides a threshold):", "",
        "| phase (bytes) | measure per request | A | B | median change | lowest and highest block median |", "| ---: | --- | ---: | ---: | ---: | --- |");
      json[c].phases = phases[c];
      for (const { phase, measures } of phases[c]) for (const [m, fig] of Object.entries(measures)) {
        out.push(`| ${phase} | ${m} | ${p3(fig.a)} | ${p3(fig.b)} | ${fmt(fig.median)} | ${fmt(fig.min)} to ${fmt(fig.max)} |`);
      }
    }
    out.push("", "| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |", "| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |");
    for (const p of [...r.placements].sort((x, y) => x.seq - y.seq)) {
      const t = p.stats[GATE];
      out.push(`| ${p.seq} | ${p.i} | ${p.A} | ${p.B} | ${t.a.toFixed(0)} | ${t.b.toFixed(0)} | ${pct(t.median)} | ${pct(t.min)} to ${pct(t.max)} | ${fmt(p.stats["cycles, user"].median)} | ${fmt(p.stats["cycles, kernel"].median)} | ${fmt(p.stats["instructions, user"].median)} | ${fmt(p.stats["L1 instruction-cache misses, user"].median)} |`);
    }
    out.push("");
  }
  out.push("## Code aligned beyond 16 bytes", "");
  for (const [side, rec] of Object.entries(run.records)) {
    out.push(`\`${side}\`: ${rec.inputs} input sections in \`.text\` (by alignment: ${Object.entries(rec.alignments).map(([a, n]) => `${a}: ${n}`).join(", ")}), ${rec.aligned.length} aligned beyond 16 bytes${rec.aligned.length ? `, the first after ${rec.sectionsBefore} sections; ${rec.list.length} symbols from it on` : ""}.`, "");
    if (!rec.aligned.length) continue;
    out.push("| section | alignment | archive(member) or object |", "| --- | ---: | --- |", ...rec.aligned.map((s) => `| \`${s.section}\` | ${s.align} | ${section(s)} |`), "");
    out.push(`The side's list, every symbol the map lists in \`.text\` from the first such section on:`, "", "| symbol | archive(member) or object |", "| --- | --- |", ...rec.list.map((s) => `| \`${s.symbol}\` | ${section(s)} |`), "");
  }
  if (run.second) out.push(`Every placement has a second pad, the smallest of 16, 32, 48 and 64 bytes whose map shows \`.data\` where the rule says, and passed the map check against its side's unpadded link:`, "", ...[...run.secondPads.values()].map((x) => `- ${x.line}`), "");
  else if (run.linkOrder) out.push("Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.", "");
  else out.push("Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.", "");
  json.exit = Object.values(json.complete).every(Boolean) ? 0 : 1;
  return { exit: json.exit, json, md: out.join("\n") };
}

// Match the predeclared retry to the original run, not to an edited copy of its report.
export function admitRetry(dir, plan, workload, inputSha) {
  const { exit, json } = report(dir);
  if (exit !== 0 || json.dry || json.workload !== workload.name || json.gated?.fixedK !== workload.K ||
      json.gated.retry || json.gated.resolution !== "not resolved") throw new Error('the first run must be complete and its A/A must read "not resolved"');
  const bytes = regularBytes(join(dir, "plan", "plan.json"));
  const expected = structuredClone(plan);
  delete expected.workloads.find((w) => w.name === workload.name).retry;
  if (hash(bytes) !== json.plan || !isDeepStrictEqual(v2.recordJson("plan/plan.json", bytes), expected) || json.inputs !== inputSha) {
    throw new Error("the retry must match the first run's plan and inputs except for retry: true on this workload");
  }
  return { run: json.run, report: hash(reportBytes(json)) };
}

const reportBytes = (json) => JSON.stringify(json, null, 1) + "\n";

export function phaseDiagnostic(dir, { legacy } = {}) {
  const { run, pilot, record } = ordinaryPilot(dir, legacy);
  const { counts, explained, followsPhase } = checkedPhase(pilot);
  return [
    `Line-phase diagnostic, ${run.workload}: run ${run.runId}, plan ${run.planSha}; eligible ordinary pilot, no K through ${K_MAX}`,
    `Ordinary pilot record SHA-256: ${record}`,
    `Ordered phase cells (A then B: 0, 16, 32, 48 bytes), counts: ${counts.join(", ")}`,
    `Leave-one-out prediction error explained by phase: ${fmt(explained)}; follows phase: ${followsPhase ? "yes" : "no"} (at least three placements per cell and at least 50% of squared error explained)`,
    "Diagnostic only. This does not size a run, resolve a threshold or authorize changing a plan.",
  ].join("\n");
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const args = process.argv.slice(2), legacy = args.includes("--legacy");
  if (legacy) args.splice(args.indexOf("--legacy"), 1);
  const diagnostic = args[0] === "--phase-diagnostic", recompute = args[0] === "--recompute-digest";
  if (diagnostic || recompute) args.shift();
  const phaseFrom = !diagnostic && !recompute && args.length === 3 && args[1] === "--phase-from" ? args.splice(1)[1] : null;
  if (args.length !== 1 || !existsSync(args[0]) || !statSync(args[0]).isDirectory()) { console.error("usage: node report.mjs [--legacy] <results dir> [--phase-from <ordinary pilot results dir>] | node report.mjs [--legacy] [--phase-diagnostic|--recompute-digest] <results dir>"); process.exit(3); }
  if (diagnostic) {
    try { console.log(phaseDiagnostic(args[0], { legacy })); } catch (e) { console.error(`phase diagnostic: ${e.message}`); process.exit(2); }
    process.exit(0);
  }
  let r;
  try { r = report(args[0], { phaseFrom, legacy }); } catch (e) { console.error(e.stack ?? String(e)); process.exit(3); }
  const bytes = reportBytes(r.json);
  if (recompute) {
    if (r.exit === 0) console.log(hash(bytes));
    else console.error(r.md);
    process.exit(r.exit);
  }
  // A prior report is itself an identity witness. A failed replay must not
  // erase the conflict and make a subsequent replay succeed.
  const file = join(args[0], "report.json");
  if (r.exit === 0) writeFileSync(file, bytes);
  else {
    try { writeFileSync(file, bytes, { flag: "wx" }); }
    catch (e) { if (e.code !== "EEXIST") throw e; }
  }
  console.log(r.md);
  process.exit(r.exit);
}
