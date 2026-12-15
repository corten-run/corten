// Candidate-versus-tag readings. The hosted PR comparator does not use this policy.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { figure, readings, unsupported } from "./compare.mjs";
import { checkIdleSample } from "./figures.mjs";
import { REFUSAL } from "./own-http1.mjs";
import { checkFileRepresentation, connect, sendEach, start } from "./probe.mjs";
import { cases, casesFor, selectConnection } from "./requests.mjs";
import { differences, historicalPlan, IMPORT_MAP_REMOVED, MarkerError, mapRemoved, normalizedReleaseAnswer, releaseAnswer, releaseMarkers, verifyDeclaredDifference } from "./release-differences.mjs";

const SHA = /^[0-9a-f]{40}$/;
const COLLECTION = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const SIDES = ["base", "head"];
const checkout = fileURLToPath(new URL(".", import.meta.url));
const git = (...args) => execFileSync("git", ["-C", checkout, ...args], { encoding: "utf8" }).trim();
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** Resolve, not guess, the two commits and the checkout that supplies the oracles. */
export function pair(tag, head) {
  assert.match(tag, /^v\d+\.\d+\.\d+$/, "give the published release tag as vX.Y.Z");
  assert.match(head, SHA, "give the exact 40-digit candidate commit");
  const base = git("rev-parse", "--verify", `refs/tags/${tag}^{commit}`);
  assert.match(base, SHA);
  assert.equal(git("rev-parse", "--verify", `${head}^{commit}`), head);
  assert.notEqual(base, head, "the candidate is the release itself");
  assert.notEqual(git("merge-base", base, head), head, "the candidate predates the release branch");
  assert.equal(git("status", "--porcelain", "--untracked-files=all", "--", "."), "", "commit the kit before collecting release evidence");
  assert.equal(git("rev-parse", "--is-shallow-repository"), "false", "release answer selection requires complete source history");
  const history = new Map();
  const includes = (ancestor, commit) => {
    if (!history.has(commit)) history.set(commit, new Set(git("rev-list", commit).split("\n")));
    return history.get(commit).has(ancestor);
  };
  return { tag, base, head, kit: git("rev-parse", "HEAD"), historical: historicalPlan(base, head, includes) };
}

export function releaseReadings(identity, { native = false, mixed = false } = {}) {
  const changed = differences(identity, mixed);
  return readings({ native }).filter(({ expect }) => !changed.has(expect.case));
}

/** Read the build's actual binary and switch record; a stale directory cannot supply evidence. */
export function buildBinding(root, side, commit) {
  const directory = join(root, side);
  assert.equal(readFileSync(join(directory, "commit"), "utf8"), `${commit}\n`, `${side} commit changed`);
  assert.ok(!existsSync(join(directory, "unbuilt")), `${side} did not build`);
  const binary = join(root, "bin", commit);
  const sum = sha256(readFileSync(binary));
  assert.equal(readFileSync(join(directory, "sha256"), "utf8"), `${sum}\n`, `${side} probe checksum changed`);
  const own = readFileSync(`${binary}.own-http1`, "utf8");
  assert.ok(own === "with\n" || own === "without\n" || own === "native\n", `${side} probe has no valid switch record`);
  assert.equal(readFileSync(join(directory, "own-http1"), "utf8"), own, `${side} switch receipt changed`);
  return { binary, sum, own: own !== "without\n", capability: own.trim() };
}

function bindings(root, identity) {
  const builds = Object.fromEntries(SIDES.map((side) => [side, buildBinding(root, side, identity[side])]));
  assert.ok(!builds.base.own || builds.head.own, "candidate lost native HTTP/1 support");
  const native = SIDES.some((side) => builds[side].capability === "native");
  const mixed = native && !builds.base.own;
  for (const side of SIDES) builds[side].native = native && builds[side].own;
  return { builds, native, mixed };
}
const probeReceipt = ({ sum, own, capability }) => ({
  sha256: sum, ownHttp1: own, ...(capability === "native" && { nativeOnly: true }),
});
const probeReceipts = (builds) => Object.fromEntries(SIDES.map((side) => [side, probeReceipt(builds[side])]));
const collectionHeader = (identity, probes, collectionId) => ({ format: "release-request-cost-readings/v2", identity, probes, collectionId });
const answerHeader = (identity, probes, collectionId) => ({ format: "release-request-cost-answers/v2", identity, probes, collectionId });
const ANSWER_GROUPS = ["historical", "kept", "turnover"];

function answerNames(changed, group) {
  if (group === "historical") return [...changed.keys()];
  assert.ok(group === "kept" || group === "turnover", "unknown release answer group");
  const scenarios = casesFor(false);
  return Object.keys(scenarios).filter((name) => !changed.has(name) && Boolean(scenarios[name].turnover) === (group === "turnover"));
}

const answerFile = (name, own) => `${name}.${casesFor(false)[name].own && !own ? "unsupported" : "http"}`;
const answerDigest = (file, bytes) => `${file} ${sha256(bytes)}`;

export function beginReleaseReadings(root, identity) {
  const { builds } = bindings(root, identity);
  const header = collectionHeader(identity, probeReceipts(builds), randomUUID());
  writeFileSync(join(root, "release-readings"), JSON.stringify(header) + "\n", { flag: "wx" });
  writeFileSync(join(root, "release-answers"), JSON.stringify(answerHeader(identity, header.probes, header.collectionId)) + "\n", { flag: "wx" });
  return { probes: header.probes, collectionId: header.collectionId, modes: Object.fromEntries(SIDES.map((side) => [side, builds[side].native])) };
}

/** Admit the bytes while finishing the capture, never from the later seal. */
export function recordReleaseAnswers(root, identity, side, group, collectionId, digests) {
  assert.ok(SIDES.includes(side), "unknown release answer side");
  const { builds, mixed } = bindings(root, identity);
  const binding = builds[side];
  const { own, native } = binding;
  const journal = join(root, "release-answers");
  const header = JSON.parse(readFileSync(journal, "utf8").split("\n", 1)[0]);
  assert.ok(isDeepStrictEqual(header, answerHeader(identity, header.probes, header.collectionId)) &&
    isDeepStrictEqual(header.probes?.[side], probeReceipt(binding)), "answer record is for different builds");
  const reading = JSON.parse(readFileSync(join(root, "release-readings"), "utf8").split("\n", 1)[0]);
  assert.ok(typeof collectionId === "string" && COLLECTION.test(collectionId) && header.collectionId === collectionId &&
    isDeepStrictEqual(reading, collectionHeader(identity, header.probes, collectionId)), "answer record is for a different collection");
  const directory = join(root, side, "answers");
  const names = answerNames(differences(identity, mixed), group);
  assert.equal(digests.length, names.length, `${side} ${group}: capture digests do not cover the exact plan`);
  const records = names.map((name, index) => {
    const file = answerFile(name, own);
    const refusal = file.endsWith(".unsupported");
    assert.ok(!existsSync(join(directory, `${name}.${refusal ? "http" : "unsupported"}`)), `${side} ${name}: both an answer and a switch refusal`);
    const bytes = readFileSync(join(directory, file));
    const digest = answerDigest(file, bytes);
    assert.ok(digests[index] === `${collectionId} ${digest}`, `${side} ${file}: does not match the capture digest`);
    if (refusal) {
      assert.ok(bytes.equals(Buffer.from(`${REFUSAL}\n`)), `${side} ${name}: no exact switch refusal`);
    } else {
      const checked = releaseAnswer(identity, side, name, bytes, native);
      assert.equal(checked.why, null, `${side} ${name}: ${checked.why}`);
    }
    return `${collectionId} ${side} ${group} ${digest}\n`;
  });
  if (records.length) appendFileSync(journal, records.join(""));
}

/** Capture declared differences separately; count.mjs captures cases that remain comparable. */
async function captureChanges(identity, side, binary, cpu, directory, collectionId, { native, mixed }) {
  selectConnection(native);
  mkdirSync(directory, { recursive: true });
  const digests = [];
  for (const name of differences(identity, mixed).keys()) {
    const { configuration, request, own, turnover } = cases[name];
    const deadline = AbortSignal.timeout(10_000);
    const port = 8080;
    const probe = await start(binary, configuration, { cpu, port, deadline, own });
    let first;
    try {
      if (turnover) {
        first = await sendEach(name, port, 3, 10_000, { deadline, check: (n, bytes) => releaseAnswer(identity, side, n, bytes, native) });
      } else {
        const connection = await connect(name, port, undefined, deadline);
        try {
          if (name.startsWith("static-304-")) await checkFileRepresentation(connection, name, port);
          for (let i = 0; i < 3; i += 1) {
            connection.write(request(port));
            const bytes = await connection.answer();
            const { why, bytes: clean } = releaseAnswer(identity, side, name, bytes, native, { live: true });
            assert.equal(why, null, `${side} ${name}: ${why}`);
            first ??= clean;
            assert.ok(first.equals(clean), `${side} ${name}: answer not repeatable`);
          }
          await connection.finishAnswers();
        } finally {
          connection.socket.destroy();
        }
      }
    } finally {
      await probe.stop();
    }
    deadline.throwIfAborted();
    const file = `${name}.http`;
    writeFileSync(join(directory, file), first, { flag: "wx" });
    digests.push(`${collectionId} ${answerDigest(file, first)}`);
  }
  return digests;
}

/** Validate and hash the very same bytes. A page used as a marker source is read only once. */
function checkedRelease(root, identity, expectedCollectionId) {
  const { builds, native, mixed } = bindings(root, identity);
  const sameProbe = builds.base.sum === builds.head.sum;
  if (sameProbe) assert.equal(builds.base.capability, builds.head.capability, "identical probes have different switch records");
  const probes = probeReceipts(builds);
  const collection = readFileSync(join(root, "release-readings"));
  const [header, ...collected] = collection.toString("utf8").split("\n");
  const started = JSON.parse(header);
  const { collectionId } = started;
  assert.ok(typeof collectionId === "string" && COLLECTION.test(collectionId) &&
    isDeepStrictEqual(started, collectionHeader(identity, probes, collectionId)), "release collection is for different builds");
  assert.ok(expectedCollectionId === undefined || expectedCollectionId === collectionId, "sealer is for a different collection");
  const plan = releaseReadings(identity, { native, mixed });
  const changed = differences(identity, mixed);
  const historical = casesFor(false);
  assert.ok(!sameProbe || changed.size === 0, "identical probes cannot prove declared wire differences");
  for (const { file, expect } of readings()) {
    if (!changed.has(expect.case)) continue;
    for (const side of SIDES) assert.ok(!existsSync(join(root, side, file)), `${side} ${file}: outside the release plan`);
  }
  assert.ok(collected.pop() === "" && collected.length === plan.length * SIDES.length, "release collection does not cover the exact plan");
  const accepted = { base: new Map(), head: new Map() };
  const read = (side, file) => {
    const files = accepted[side];
    if (!files.has(file)) files.set(file, readFileSync(join(root, side, file)));
    return files.get(file);
  };
  const answers = readFileSync(join(root, "release-answers"));
  const [answerStart, ...captured] = answers.toString("utf8").split("\n");
  const answerStarted = JSON.parse(answerStart);
  assert.ok(isDeepStrictEqual(answerStarted, answerHeader(identity, probes, answerStarted.collectionId)), "answer record is for different builds");
  assert.ok(answerStarted.collectionId === collectionId, "answer record is for a different collection");
  const names = Object.keys(historical);
  assert.ok(captured.pop() === "" && captured.length === names.length * SIDES.length, "answer record does not cover the exact plan");
  for (const side of SIDES) {
    const expected = new Set(names.map((name) => answerFile(name, builds[side].own)));
    const present = readdirSync(join(root, side, "answers"));
    assert.ok(present.length === expected.size && present.every((file) => expected.has(file)), `${side}: answer files do not match the exact plan`);
  }
  let answerIndex = 0;
  for (const group of ANSWER_GROUPS) {
    for (const side of SIDES) {
      for (const name of answerNames(changed, group)) {
        const file = answerFile(name, builds[side].own);
        const digest = answerDigest(file, read(side, `answers/${file}`));
        assert.ok(captured[answerIndex++] === `${collectionId} ${side} ${group} ${digest}`,
          `${side} ${file}: does not match the answer record`);
      }
    }
  }
  const casesCompared = [];
  const buildMarkerDifferences = [];
  const notCompared = [];
  const count = [];
  const idle = new Map();
  let markers;
  // A release with the import map and a candidate without it is that declared change; the other
  // way round is not, refused as soon as an answer that differs needs the markers.
  const getMarkers = () => markers ??= (() => {
    const sides = SIDES.map((side) => {

      const page = read(side, "answers/page.http");
      assert.equal(releaseAnswer(identity, side, "page", page, builds[side].native).why, null);
      return releaseMarkers(page);
    });
    if (sides[1].hash !== null && sides[0].hash === null) throw new MarkerError("the candidate's pages have an import map its release's do not");
    return sides;
  })();
  for (const name of names) {
    const rows = SIDES.map((side) => {
      const bytes = read(side, `answers/${answerFile(name, builds[side].own)}`);
      const { own, native } = builds[side];
      if (historical[name].own && !own) {
        assert.ok(bytes.equals(Buffer.from(`${REFUSAL}\n`)), `${side} ${name}: no exact switch refusal`);
        return null;
      }
      const checked = releaseAnswer(identity, side, name, bytes, native);
      assert.equal(checked.why, null, `${side} ${name}: ${checked.why}`);
      return checked.bytes;
    });
    if (changed.has(name)) {
      assert.ok(rows.every(Boolean), `${name}: missing declared change`);
      verifyDeclaredDifference(name, rows[0], rows[1], getMarkers);
      const { base, candidate, reason, source } = changed.get(name);
      notCompared.push({ case: name, base, candidate, reason, source, answers: rows.map(sha256) });
    } else if (!rows.every(Boolean)) {
      notCompared.push({ case: name, reason: "App::own_http1 is absent", unavailable: SIDES.filter((_, index) => rows[index] === null) });
    } else {
      if (!rows[0].equals(rows[1])) {
        assert.ok(!sameProbe, `${name}: identical probes produced different answers`);
        try {
          const [a, b] = getMarkers();
          assert.ok(normalizedReleaseAnswer(name, rows[0], a, mapRemoved([a, b])).equals(normalizedReleaseAnswer(name, rows[1], b, mapRemoved([a, b]))));
        } catch (error) {
          if (error instanceof MarkerError) throw error;
          throw new Error(`${name}: unexplained wire difference`);
        }
        buildMarkerDifferences.push({ case: name, answers: rows.map(sha256) });
      }
      casesCompared.push(name);
    }
  }
  // Markers are read when some answer differs, as one does when the import map went.
  const importMap = markers && mapRemoved(markers);

  let next = 0;
  for (const { file, expect } of plan) {
    const row = Object.fromEntries(SIDES.map((side) => {
      const bytes = read(side, file);
      const text = bytes.toString("utf8");
      const expected = { ...expect, connection: builds[side].native ? "native" : "historical" };
      let value = null;
      if (historical[expect.case].own && !builds[side].own) {
        assert.equal(unsupported(text, expected), REFUSAL, `${side} ${file}: missing switch refusal`);
      } else {
        value = figure(text, expected);
        assert.ok(value, `${side} ${file}: no whole figure`);
      }
      assert.ok(collected[next++] === `${collectionId} ${side} ${file} ${sha256(bytes)}`, `${side} ${file}: does not match the collection record`);
      return [side, value];
    }));
    if (expect.kind === "idle-allocator") {
      const key = file.replace(/-\d+\.json$/, "");
      if (!idle.has(key)) idle.set(key, []);
      idle.get(key).push(row);
    }
    const instructions = expect.kind === "instructions" && row.base && row.head;
    const delta = instructions ? BigInt(row.head.median) - BigInt(row.base.median) : 0n;
    const overTwoPercent = !sameProbe && instructions && delta * 50n > BigInt(row.base.median);
    const sameProbeInconsistent = sameProbe && instructions &&
      (delta < 0n ? -delta : delta) * 50n > BigInt(Math.min(row.base.median, row.head.median));
    count.push({ file, ...row, ...(overTwoPercent && { overTwoPercent: true }), ...(sameProbeInconsistent && { sameProbeInconsistent: true }) });
  }
  for (const [key, rows] of idle) {
    const pages = new Set();
    for (const side of SIDES) {
      const samples = rows.map((row) => row[side]).filter(Boolean);
      if (samples.length === 0) continue;
      for (const sample of samples) pages.add(sample.page);
      checkIdleSample(side, samples.map((sample) => sample.allocator.live), samples[0].page, samples[0].connections);
    }
    assert.ok(pages.size <= 1, `${key}: different page sizes`);
  }
  const report = {
    format: "release-request-cost/v1",
    ...identity,
    probes,
    sameProbe,
    ...(mixed && { connectionComparison: "Unsuffixed slots compare the tag on hyper and the candidate on Corten's native connection; the tag cannot run the -own slots." }),
    casesCompared, buildMarkerDifferences, ...(importMap && { importMap: IMPORT_MAP_REMOVED }), notCompared, readings: count,
  };
  const files = Object.fromEntries(SIDES.map((side) => [side,
    Object.fromEntries([...accepted[side]].map(([file, bytes]) => [file, sha256(bytes)]))]));
  return { report, seal: { format: "release-request-cost-seal/v2", identity, probes, collection: sha256(collection), answers: sha256(answers), files } };
}

export const releaseReport = (root, identity) => checkedRelease(root, identity).report;

export function sealRelease(root, identity, collectionId) {
  assert.ok(typeof collectionId === "string" && COLLECTION.test(collectionId), "sealing requires the collector's ID");
  const { seal } = checkedRelease(root, identity, collectionId);
  writeFileSync(join(root, "release-complete"), JSON.stringify(seal) + "\n", { flag: "wx" });
}

export function sealedReleaseReport(root, identity) {
  const saved = JSON.parse(readFileSync(join(root, "release-complete"), "utf8"));
  const { report, seal } = checkedRelease(root, identity);
  assert.ok(isDeepStrictEqual(saved, seal), "release seal does not match the accepted bytes");
  return report;
}

async function main([mode, first, ...rest]) {
  if (mode === "pair" && rest.length === 1) {
    console.log(JSON.stringify(pair(first, rest[0])));
    return;
  }
  const root = first;
  const identity = JSON.parse(readFileSync(join(root, "release-pair.json"), "utf8"));
  assert.deepEqual(identity, pair(identity.tag, identity.head), "release tag, candidate or kit changed");
  if (mode === "plan" && rest.length === 0) {
    const { native, mixed } = bindings(root, identity);
    for (const { file, script, options } of releaseReadings(identity, { native, mixed })) console.log([file, script, ...options].join(" "));
  } else if (mode === "changed" && rest.length === 0) {
    const { mixed } = bindings(root, identity);
    console.log([...differences(identity, mixed).keys()].join(","));
  } else if (mode === "matching-historical" && rest.length === 0) {
    console.log(identity.historical.head.join(","));
  } else if (mode === "capture" && rest.length === 5 && SIDES.includes(rest[0]) && COLLECTION.test(rest[4])) {
    const [side, cpu, expectedSum, expectedSwitch, collectionId] = rest;
    const { builds, mixed } = bindings(root, identity);
    const { binary, sum, capability, native } = builds[side];
    assert.ok(sum === expectedSum && capability === expectedSwitch, `${side} probe no longer matches release collection`);
    const digests = await captureChanges(identity, side, binary, cpu, join(root, side, "answers"), collectionId, { native, mixed });
    recordReleaseAnswers(root, identity, side, "historical", collectionId, digests);
  } else if (mode === "record-answers" && rest.length === 3 && ["kept", "turnover"].includes(rest[1])) {
    const lines = readFileSync(0, "utf8").split("\n");
    assert.equal(lines.pop(), "", "capture digest stream did not finish");
    recordReleaseAnswers(root, identity, ...rest, lines);
  } else if (mode === "begin" && rest.length === 0) {
    const { collectionId, probes, modes } = beginReleaseReadings(root, identity);
    console.log(collectionId);
    for (const side of SIDES) console.log(side, identity[side], probes[side].sha256,
      probes[side].nativeOnly ? "native" : probes[side].ownHttp1 ? "with" : "without", modes[side] ? "1" : "0");
  } else if (mode === "seal" && rest.length === 1) {
    sealRelease(root, identity, rest[0]);
  } else if (mode === "report" && rest.length === 0) {
    console.log(JSON.stringify(sealedReleaseReport(root, identity), null, 2));
  } else {
    throw new Error("usage: node release.mjs report <release-directory>");
  }
}

if (import.meta.main ?? (process.argv[1] !== undefined && existsSync(process.argv[1]) && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url))) {
  await main(process.argv.slice(2));
}
