// Advisory evidence only. The ordinary comparator still decides answers and all three costs.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { figure, readings } from "./compare.mjs";
import { codeIdentity, differences, image } from "./reach.mjs";

const sides = /** @type {const} */ (["base", "head"]);
const nat = (/** @type {number} */ n) => Number.isSafeInteger(n) && n >= 0;

/** @param {any} reach @param {number} instructions @param {number} size @returns {import('./reach.mjs').Reach | null} */
export function validatedReach(reach, instructions, size) {
  if (!reach || !nat(reach.outside) || !nat(reach.unknown) || !nat(reach.mapped) || !reach.mapped ||
      reach.mapped + reach.outside + reach.unknown !== instructions || !Array.isArray(reach.functions) ||
      !reach.functions.length || reach.functions.some((/** @type {number} */ i, /** @type {number} */ at) => !nat(i) || i >= size || (at && reach.functions[at - 1] >= i))) return null;
  return reach;
}

export function readEvidence(directory, file) {
  try { return readFileSync(join(directory, file), "utf8"); }
  catch (error) { if (error.code !== "ENOENT") throw error; return ""; }
}

export function pairFor(builds, joined, load = image) {
  const collection = readEvidence(joined, "collection").trimEnd();
  if (!collection) return { unavailable: "No verified collection record; reach is unavailable." };
  const pair = /^pair ([a-f0-9]{64}) ([a-f0-9]{64})$/.exec(collection);
  if (!pair) return { unavailable: collection.startsWith("single ") ? "One verified binary was counted; no two-build reach map." : "No distinct built pair." };
  const commits = sides.map(side => {
    const commit = readEvidence(joined, `${side}/commit`);
    if (!/^[a-f0-9]{40}\n$/.test(commit) || readEvidence(builds, `${side}/commit`) !== commit) throw new Error("reach source commit does not match the build record");
    return commit.trimEnd();
  });
  const images = commits.map((commit, i) => {
    const probe = load(join(builds, "bin", commit));
    if (probe.sha256 !== pair[i + 1] || readEvidence(builds, `${sides[i]}/sha256`) !== `${probe.sha256}\n`) throw new Error("reach probe does not match its build checksum");
    return probe;
  });
  const native = sides.some(side => readEvidence(joined, `${side}/own-http1`) === "native\n");
  return { commits, images, native };
}

export function report(builds, joined, replay) {
  const began = performance.now();
  const { unavailable, commits, images, native } = pairFor(builds, joined);
  const run = process.env.GITHUB_RUN_ID ?? null, attempt = process.env.GITHUB_RUN_ATTEMPT ?? null;
  if (unavailable) return { run, attempt, unavailable };
  const mapped = mapCases(images, native, (side, file) => readEvidence(replay, `${side}/${file}`), (side, file) => readEvidence(joined, `${side}/${file}`));
  return {
    run, attempt, probes: Object.fromEntries(sides.map((side, i) => [side, { commit: commits[i], sha256: images[i].sha256, extentSha256: images[i].extentSha256 }])),
    connection: native ? "native" : "historical", ...mapped, seconds: (performance.now() - began) / 1000,
  };
}

function dataChanges(images) {
  const entries = images.map(({ data = [] }) => new Map(data.map(entry => [entry.name, entry])));
  return [...new Set(entries.flatMap(table => [...table.keys()]))].flatMap(name => {
    const base = entries[0].get(name), head = entries[1].get(name);
    if (base && head && base.digest === head.digest && base.normalized === head.normalized) return [];
    return [{ name, base, head, status: base && head && base.normalized === head.normalized ? "layout only" : "unattributable data difference" }];
  });
}

function identityDifference(base, head, phase, field) {
  const collect = side => new Set(side.windows.flatMap(w => w[phase][field]));
  const a = collect(base), b = collect(head);
  return { baseOnly: [...a].filter(id => !b.has(id)).sort(), headOnly: [...b].filter(id => !a.has(id)).sort() };
}

const into = (table, key, value) => {
  if (!table.has(key)) table.set(key, []);
  table.get(key).push(value);
};

/** Independent replays never replace the original count. Missing evidence blocks a clear row. */
export function mapCases(images, native, receipt, original = receipt) {
  const changed = differences(images[0].code, images[1].code);
  const data = dataChanges(images);
  const changedIds = sides.map(side => new Map(changed.flatMap((change, i) => change[side] === undefined ? [] : [[change[side], i]])));
  const reaches = images.map(() => new Map()), startup = images.map(() => new Map());
  const cases = [];
  for (const { file, expect } of readings({ native })) {
    if (expect.kind !== "instructions") continue;
    const countedChanges = new Set(), startupChanges = new Set();
    const [base, head] = sides.map((side, i) => {
      const accepted = figure(original(side, file), expect);
      if (!accepted) return null;
      const found = figure(receipt(side, file), expect);
      const bound = found?.probeSha256 === images[i].sha256 && found?.extentSha256 === images[i].extentSha256;
      const windows = bound ? found.windows.map((window, index) => {
        const observe = (value, total, changes, sightings) => {
          const observed = validatedReach(value, total, images[i].code.length);
          if (!observed) return null;
          for (const id of observed.functions) {
            const change = changedIds[i].get(id);
            if (change === undefined) continue;
            changes.add(change);
            into(sightings, id, { file, window: index + 1 });
          }
          const { functions, ...costs } = observed;
          const entries = functions.map(id => images[i].code[id]);
          return { ...costs, identities: entries.map(codeIdentity), raw: entries.map(entry => JSON.stringify(entry.names)) };
        };
        return {
          count: observe(window.reach, window.instructions, countedChanges, reaches[i]),
          before: observe(window.startupReach, window.startupInstructions, startupChanges, startup[i]),
        };
      }) : [];
      return { counts: accepted.counts, median: accepted.median, replayCounts: bound ? found.counts : null, windows };
    });
    const baseSpan = base ? Math.max(...base.counts) - Math.min(...base.counts) : null;
    const movement = base && head ? head.median - base.median : null;
    const blockers = [];
    const identityDifferences = {};
    const affected = set => [...set].filter(i => changed[i].status !== "layout only");
    if (!base || !head) blockers.push("missing figure");
    else if ([base, head].some(s => s.windows.length !== 3 || s.windows.some(w => !w.count || !w.before))) blockers.push("missing reach");
    else {
      if ([base, head].some(s => s.windows.some(w => w.count.unknown || w.before.unknown))) blockers.push("unattributed instructions");
      for (const phase of ["count", "before"]) {
        const raw = identityDifference(base, head, phase, "raw");
        const normalized = identityDifference(base, head, phase, "identities");
        identityDifferences[phase] = { raw: [raw.baseOnly.length, raw.headOnly.length], normalized };
      }
      if (Object.values(identityDifferences).some(({ normalized: { baseOnly, headOnly } }) => baseOnly.length || headOnly.length)) blockers.push("reached identities differ");
    }
    if (affected(countedChanges).length) blockers.push("different code ran");
    if (affected(startupChanges).length) blockers.push("different code ran before the window");
    if (data.some(section => section.status !== "layout only")) blockers.push("unattributable data difference");
    for (const side of [base, head]) for (const window of side?.windows ?? []) for (const phase of [window.count, window.before]) {
      if (!phase) continue;
      delete phase.identities;
      delete phase.raw;
    }
    const used = new Set([...countedChanges, ...startupChanges]);
    cases.push({ file, name: String(expect.case), depth: Number(expect.depth), base, head, baseSpan, movement,
      changedExtents: affected(countedChanges).length, beforeExtents: affected(startupChanges).length,
      layoutExtents: [...used].filter(i => changed[i].status === "layout only").length,
      unmatchedExtents: [...used].filter(i => changed[i].status === "unmatched").length,
      unmatchedOnly: affected(used).length > 0 && affected(used).every(i => changed[i].status === "unmatched") && blockers.every(b => ["different code ran", "different code ran before the window", "reached identities differ"].includes(b)),
      status: blockers[0] ?? "no different code observed in replay", blockers, identityDifferences });
  }
  const code = changed.map(change => ({ status: change.status, ...Object.fromEntries(sides.flatMap((side, i) => {
    const id = change[side];
    return id === undefined ? [] : [[side, { ...images[i].code[id], reached: reaches[i].get(id) ?? [], ranBeforeWindow: startup[i].get(id) ?? [] }]];
  })) }));
  return { cases, code, data };
}

export function summary(value) {
  if (value.unavailable) return value.unavailable;
  const { code, cases, data } = value;
  const statuses = ["changed", "added", "removed", "unmatched", "layout only"].map(status => `${code.filter(entry => entry.status === status).length} ${status}`).join(", ");
  return [
    `${statuses} probe ELF code extents; ${data.filter(d => d.status !== "layout only").length} unresolved initialized-data section differences.`,
    `${cases.filter(r => !r.blockers.length && r.layoutExtents).length} clear only after ignoring proven layout changes; ${cases.filter(r => r.unmatchedOnly).length} rows blocked only by unmatched extents.`,
    "", "This advisory replay compares self instruction reach before and inside its own count windows, plus initialized data in the probe ELF. It does not compare loaded libraries, runtime data or arbitrary requests. Original counted medians are shown separately. A clear replay is not proof about the original windows and cannot waive a miss.",
    "", "| Instruction row | Replay status | Base span | Median movement |", "| --- | --- | ---: | ---: |",
    ...cases.map(({ file, status, blockers, baseSpan, movement }) => `| \`${file}\` | ${blockers.join("; ") || status} | ${baseSpan ?? "none"} | ${movement ?? "none"} |`),
  ].join("\n");
}

if (import.meta.main) {
  const [builds, joined, replay, ...rest] = process.argv.slice(2);
  if (!builds || !joined || !replay || rest.length) throw new Error("usage: reach-report.mjs <builds> <verified counted readings> <reach replay>");
  const result = report(builds, joined, replay);
  console.error(summary(result));
  console.log(JSON.stringify(result));
}
