// node --test bench/request-cost/job.test.mjs
// job.sh, which the hosted job runs, run whole in a copy of the kit whose build.sh, count.mjs,
// idle.mjs and compare.mjs are stand-ins, in a checkout made here: what it builds and runs, and
// what it leaves when there is no merge base, a build fails, a run is refused or the time is
// spent. The real compare.mjs reads the recorded failures. Nothing is built or counted. It is a
// bash script that uses git and Linux process groups, so these run on Linux only.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { allocatorReport, compare, readings } from "./compare.mjs";
import { cases } from "./requests.mjs";

const kept = Object.keys(cases).filter((name) => !cases[name]?.turnover).join(",");
const turnover = Object.keys(cases).filter((name) => cases[name]?.turnover).join(",");
const RELEASE_ID = "11111111-1111-4111-8111-111111111111";

const kit = dirname(fileURLToPath(import.meta.url));
const linux = process.platform === "linux" && spawnSync("bash", ["-c", "git --version"]).status === 0;
const skip = !linux && "needs Linux with bash and git";
const allocatorPlan = readings({ allocator: true });
const allocatorCases = Object.fromEntries(allocatorPlan.map(({ options, expect }) => [options.join(" "), expect]));

const standIns = {
  // sh build.sh <commit> <directory>: a probe that is a file, or a build that does not compile.
  "build.sh": [
    'echo "   Compiling probe v0.0.0"',
    'if [ "$1" = "${STAND_IN_FAILS:-}" ]; then echo "error: could not compile the probe" >&2; exit 101; fi',
    'if [ "$1" = "${STAND_IN_WAITS:-}" ]; then trap \'echo "build got TERM"; exit 0\' TERM; while :; do sleep 1; done; fi',
    'if [ "$1" = "${STAND_IN_HANGS:-}" ]; then trap \'\' TERM; echo "build waiting"; exec sleep 60; fi',
    'if [ "$1" = "${STAND_IN_KILLS:-}" ]; then sh -c \'echo "another process sent KILL"; kill -KILL "$1"\' killer "$$"; fi',
    'if [ "$1" = "${STAND_IN_EXITS_124:-}" ]; then echo "exiting 124" >&2; exit 124; fi',
    'mkdir -p "$2/bin"',
    'echo "#!/bin/sh" > "$2/bin/$1"',
    'if [ "$1" = "${STAND_IN_DIFFERS:-}" ]; then echo "# different probe" >> "$2/bin/$1"; fi',
    'chmod +x "$2/bin/$1"',
    'if [ "$1" = "${STAND_IN_WITHOUT:-}" ]; then echo without; elif [ "$1" = "${STAND_IN_NATIVE:-}" ]; then echo native; else echo with; fi > "$2/bin/$1.own-http1"',
    'echo "built $2/bin/$1"',
  ],
  // node compare.mjs --readings: the two required runs or the separate idle diagnostic.
  "compare.mjs": [
    `if (process.argv.includes("--allocator")) console.log(${JSON.stringify(allocatorPlan.map(({ file, script, options }) => [file, script, ...options].join(" ")).join("\n"))});`,
    'else if (process.argv.at(-1) === "turnover") console.log("count-switch.json count.mjs --json --cases switch");',
    'else console.log("count-get.json count.mjs --json --cases get\\nidle-silent-1.json idle.mjs --json --silent");',
  ],
  "release.mjs": [
    'import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";',
    'import { join } from "node:path";',
    'const [mode, root, side, group, id] = process.argv.slice(2);',
    'if (mode !== "pair") readFileSync(join(root, "release-pair.json"));',
    'if (mode === "pair") console.log(JSON.stringify({ tag: root, base: process.env.STAND_IN_TAG, head: side }));',
    'else if (mode === "changed") console.log(process.env.STAND_IN_HISTORICAL ? "" : "prefill-f32");',
    'else if (mode === "matching-historical") console.log(process.env.STAND_IN_HISTORICAL ?? "");',
    'else if (mode === "plan") {',
    '  console.log("count-get.json count.mjs --json --cases get");',
    '  if (process.env.STAND_IN_HISTORICAL) console.log("count-prefill-f32.json count.mjs --json --cases prefill-f32");',
    '  const turn = process.env.STAND_IN_TURNOVER;',
    '  if (turn) console.log(`count-${turn}.json count.mjs --json --cases ${turn}`);',
    '}',
    'else if (mode === "begin") {',
    '  writeFileSync(join(root, "release-readings"), "started\\n", { flag: "wx" });',
    '  writeFileSync(join(root, "release-answers"), "started\\n", { flag: "wx" });',
    `  console.log("${RELEASE_ID}");`,
    '  for (const bind of ["base", "head"]) {',
    '    const files = ["commit", "sha256", "own-http1"].map(file => readFileSync(join(root, bind, file), "utf8").trim());',
    '    console.log(bind, ...files, files[2] === "native" ? "1" : "0");',
    '  }',
    '}',
    'else if (mode === "capture") {',
    `  if (process.argv[8] !== "${RELEASE_ID}") process.exit(2);`,
    '  const at = join(root, side, "answers");',
    '  mkdirSync(at, { recursive: true });',
    '  if (!process.env.STAND_IN_HISTORICAL) writeFileSync(join(at, "prefill-f32.http"), side);',
    '  appendFileSync(join(root, "release-answers"), `${side} historical\\n`);',
    '} else if (mode === "record-answers") {',
    '  const file = `${group === "kept" ? "get" : process.env.STAND_IN_TURNOVER}.http`;',
    '  readFileSync(join(root, side, "answers", file));',
    `  if (id !== "${RELEASE_ID}") process.exit(2);`,
    '  if (!readFileSync(0, "utf8").split("\\n").includes(`${id} ${file} an-answer-digest`)) process.exit(2);',
    '  appendFileSync(join(root, "release-answers"), `${side} ${group}\\n`);',
    '  appendFileSync(process.env.STAND_IN_CALLS, `record ${side} ${group}\\n`);',
    `} else if (mode === "seal" && side === "${RELEASE_ID}") writeFileSync(join(root, "release-complete"), "finished");`,
    'else process.exit(2);',
  ],
  // node count.mjs <probe> --cpu <cpu> <options>: notes the call, as `<commit> <options>`, and
  // does what STAND_IN_DOES says of that call's first time, second time and so on: refuses as the
  // kit does, exits 124, waits for or ignores TERM, or prints a line and ends. One allocator
  // stand-in can signal its own waiting job after writing the last complete line.
  "count.mjs": [
    'import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";',
    'import { basename, join } from "node:path";',
    "const [probe, , , ...options] = process.argv.slice(2);",
    'const call = `${basename(probe)} ${options.join(" ")}`;',
    'if (process.env.STAND_IN_CHECK_MODES) {',
    '  const native = process.env.REQUEST_COST_NATIVE;',
    '  const wanted = basename(probe) === process.env.STAND_IN_NATIVE ? "1" : "0";',
    '  if (native !== wanted) throw new Error(`expected mode ${wanted}, got ${native}`);',
    '}',
    "const calls = process.env.STAND_IN_CALLS;",
    'const before = existsSync(calls) ? readFileSync(calls, "utf8").split("\\n").filter((line) => line === call).length : 0;',
    "appendFileSync(calls, `${call}\\n`);",
    'const does = JSON.parse(process.env.STAND_IN_DOES ?? "{}")[call]?.[before];',
    'if (options[0] === "--answers") {',
    "  mkdirSync(options[1], { recursive: true });",
    '  for (const name of (options[3] ?? "get").split(",")) {',
    '    writeFileSync(join(options[1], `${name}.http`), "an answer");',
    '    if (options.includes("--answer-digests")) console.log(`${options[options.indexOf("--answer-digests") + 1]} ${name}.http an-answer-digest`);',
    '  }',
    '  if (does === "fails after answers") process.exit(1);',
    '  if (process.env.STAND_IN_CUTOFF && (!options[3] || options[3].includes("switch"))) writeFileSync(process.env.STAND_IN_CUTOFF, "spent");',
    '} else if (process.env.STAND_IN_HEAD_SELECTOR) {',
    '  const selector = process.env.STAND_IN_HEAD_SELECTOR;',
    '  const head = process.env.STAND_IN_HEAD_COMMIT;',
    '  writeFileSync(selector, `${before === 0 && basename(probe) !== head ? basename(probe) : head}\\n`);',
    '  console.log(JSON.stringify({ call }));',
    '} else if (process.env.STAND_IN_CHANGE_FILE) {',
    '  appendFileSync(process.env.STAND_IN_CHANGE_FILE, "changed\\n");',
    '  console.log(JSON.stringify({ call }));',
    '} else if (does === "refuses") {',
    '  console.error("valgrind: a line that is not the reason\\nError: not a count: the stand-in refuses\\n    at a line of a stack");',
    "  process.exit(1);",
    '} else if (does === "prints then fails") {',
    '  console.log(JSON.stringify({ call }));',
    '  console.error("Error: failure after output");',
    "  process.exit(1);",
    '} else if (does === "exits 124") {',
    "  process.exit(124);",
    '} else if (does === "exits on TERM" || does === "ignores TERM") {',
    '  if (does === "exits on TERM") process.on("SIGTERM", () => process.exit(0));',
    '  if (does === "ignores TERM") {',
    '    process.on("SIGTERM", () => {});',
    '    console.error("Error: earlier output is not why this reading stopped");',
    '  }',
    '  process.stdout.write(\'{"kind":"instructions","case":"get","counts":[1001,\');',
    "  setInterval(() => {}, 1000);",
    '} else if (options.includes("--allocator")) {',
    `  const expect = ${JSON.stringify(allocatorCases)}[options.join(" ")];`,
    '  writeFileSync(1, JSON.stringify({ ...expect, page: 4096, before: 4096, after: 8192, grown: 4096, bytes: 1, allocator: { live: 17, threadNet: 1, active: 4096 }, sweepNanos: [1, 2] }) + "\\n");',
    '  if (does === "interrupts diagnostics") process.kill(Number(process.env.STAND_IN_JOB_PID), "SIGTERM");',
    "} else {",
    "  console.log(JSON.stringify({ call }));",
    "}",
  ],
};

/**
 * A copy of the kit that is job.sh and the stand-ins, and a checkout to run it in: a commit, a
 * change that left it, what the base gained since and, unless `merged` is false, their merge, as
 * a pull request's checkout is. `job(asked, ...args)` runs job.sh there.
 * @param {import("node:test").TestContext} t @param {{ merged?: boolean, escapedPath?: boolean, realPlan?: boolean }} [given]
 */
function fixture(t, { merged = true, escapedPath = false, realPlan = false } = {}) {
  const at = mkdtempSync(join(tmpdir(), "request-cost-job-"));
  t.after(() => rmSync(at, { recursive: true, force: true }));
  const [copy, checkout, builds, calls] = ["kit", "checkout", escapedPath ? "builds\\with a backslash" : "builds", "calls"].map((name) => join(at, name));
  mkdirSync(copy);
  mkdirSync(checkout);
  copyFileSync(join(kit, "job.sh"), join(copy, "job.sh"));
  // Exercise the real case list without keeping a second list of its module dependencies.
  const requests = new URL("./requests.mjs", import.meta.url).href;
  writeFileSync(join(copy, "requests.mjs"), `export { cases } from ${JSON.stringify(requests)};\n`);
  for (const [name, lines] of Object.entries(standIns)) writeFileSync(join(copy, name), `${name.endsWith(".sh") ? "#!/bin/sh\n" : ""}${lines.join("\n")}\n`);
  copyFileSync(join(copy, "count.mjs"), join(copy, "idle.mjs"));
  if (realPlan) {
    writeFileSync(join(copy, "compare.mjs"), `import { execFileSync } from "node:child_process";
      process.stdout.write(execFileSync(process.execPath, [${JSON.stringify(join(kit, "compare.mjs"))}, ...process.argv.slice(2)]));\n`);
    writeFileSync(join(copy, "date"), `#!/bin/sh
if [ "$1" = +%s ]; then
  if [ -f "$STAND_IN_CUTOFF" ]; then echo 101; else echo 100; fi
else
  exec /bin/date "$@"
fi
`, { mode: 0o755 });
  }
  // The caller's GIT_DIR and the like would choose another repository.
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")));
  const git = (/** @type {string[]} */ ...args) => {
    const run = spawnSync("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", ...args], { cwd: checkout, env, encoding: "utf8" });
    assert.equal(run.status, 0, `git ${args.join(" ")}: ${run.stderr}`);
    return run.stdout.trim();
  };
  const commit = (/** @type {string} */ message) => git("commit", "-q", "--allow-empty", "-m", message) || git("rev-parse", "HEAD");
  git("init", "-q", "-b", "main");
  const base = commit("where the change left the base");
  let head = "";
  if (merged) {
    git("switch", "-q", "-c", "change");
    head = commit("the change");
    git("switch", "-q", "main");
    commit("what the base gained since");
    git("merge", "-q", "--no-ff", "--no-edit", "change");
  }
  const job = (/** @type {Record<string, string>} */ asked, /** @type {string[]} */ ...args) =>
    spawnSync("bash", ["-c", 'if [ -n "$STAND_IN_WRITER_LOCK" ]; then exec 9<"$STAND_IN_WRITER_LOCK"; flock -n 9 || exit 3; fi; export STAND_IN_JOB_PID=$$; exec bash "$@"',
      "job fixture", join(copy, "job.sh"), ...args], { cwd: checkout, env: { ...env, STAND_IN_CALLS: calls, ...(realPlan && { PATH: `${copy}:${env.PATH}`, STAND_IN_CUTOFF: `${calls}.cutoff` }), ...asked }, encoding: "utf8" });
  const releaseDuringMergeBase = (/** @type {string} */ tag) => spawnSync("bash", ["-c", `
export SCRIPT="$1" DIRECTORY="$2" STAND_IN_TAG="$3" CANDIDATE="$4"
git() {
  if [ "$1" = merge-base ]; then
    bash "$SCRIPT" build-release "$DIRECTORY" v0.3.1 "$CANDIDATE" >&2 || return 1
  fi
  command git "$@"
}
export -f git
exec bash "$SCRIPT" build "$DIRECTORY"
`, "merge-base interleaving", join(copy, "job.sh"), builds, tag, head], { cwd: checkout, env, encoding: "utf8" });
  const ordinaryAfterReleaseMkdir = (/** @type {string} */ tag) => spawnSync("bash", ["-c", `
export SCRIPT="$1" DIRECTORY="$2" STAND_IN_TAG="$3"
mkdir() {
  command mkdir "$@" || return
  if [ "$#" = 2 ] && [ "$1" = -- ] && [ "$2" = "$DIRECTORY" ]; then
    bash "$SCRIPT" build "$DIRECTORY" >&2 || return
  fi
}
export -f mkdir
exec bash "$SCRIPT" build-release "$DIRECTORY" v0.3.1 "$4"
`, "release mkdir interleaving", join(copy, "job.sh"), builds, tag, head], { cwd: checkout, env, encoding: "utf8" });
  /** The calls of the stand-in for count.mjs and idle.mjs, in order. */
  const called = () => (existsSync(calls) ? readFileSync(calls, "utf8").trimEnd().split("\n") : []);
  const left = (/** @type {string} */ file) => (existsSync(join(builds, file)) ? readFileSync(join(builds, file), "utf8") : null);
  const compared = (description = "Request path: counted") => compare(join(builds, "base"), join(builds, "head"), { description });
  return { builds, base, head, job, called, left, compared, releaseDuringMergeBase, ordinaryAfterReleaseMkdir };
}

/** An hour from now, and `seconds` from now, in seconds since the epoch. */
const later = (seconds = 3600) => String(Math.floor(Date.now() / 1000) + seconds);

test("the release collector uses each probe's mode and the ordinary collector refuses the mixed pair", { skip }, async (t) => {
  for (const releasing of [false, true]) await t.test(releasing ? "release" : "ordinary", (t) => {
    const { builds, base, head, job, called, left } = fixture(t);
    const env = { STAND_IN_TAG: base, STAND_IN_WITHOUT: base, STAND_IN_NATIVE: head, STAND_IN_CHECK_MODES: "1", STOP_AT: later() };
    const built = releasing ? job(env, "build-release", builds, "v0.3.1", head) : job(env, "build", builds);
    assert.equal(built.status, 0, built.stderr);
    const read = job(env, releasing ? "read-release" : "read", builds, "3");
    if (releasing) {
      assert.equal(read.status, 0, read.stderr);
      assert.match(read.stdout, /tag on hyper.*candidate on Corten's native/);
      assert.equal(left("release-complete"), "finished");
    } else {
      assert.equal(read.status, 1);
      assert.match(read.stderr, /both probes must support the native connection/);
      assert.deepEqual(called(), []);
    }
  });
});

test("a release excludes changed captures from ordinary collection and seals only a completed pair", { skip }, (t) => {
  const { builds, base, head, job, called, left } = fixture(t);
  const built = job({ STAND_IN_TAG: base }, "build-release", builds, "v0.3.1", head);
  assert.equal(built.status, 0, built.stderr);
  assert.deepEqual(JSON.parse(left("release-pair.json") ?? "null"), { tag: "v0.3.1", base, head });
  const success = job({ STOP_AT: later() }, "read-release", builds, "3");
  assert.equal(success.status, 0, success.stderr);
  assert.equal(left("release-complete"), "finished");
  assert.equal(left("base/answers/prefill-f32.http"), "base");
  assert.equal(left("head/answers/prefill-f32.http"), "head");
  const row = (side) => `${RELEASE_ID} ${side} count-get.json ${createHash("sha256").update(left(`${side}/count-get.json`) ?? "").digest("hex")}\n`;
  assert.equal(left("release-readings"), `started\n${row("base")}${row("head")}`);
  assert.equal(left("release-answers"), "started\nbase historical\nhead historical\nbase kept\nhead kept\n");
  assert.equal(left("release-reading.tmp"), null);
  assert.ok(called().filter((call) => call.includes(" --answers ")).every((call) => !call.split(/[ ,]/).includes("prefill-f32")));
  const count = head + " --json --cases get";
  const failure = job({
    STOP_AT: later(),
    STAND_IN_DOES: JSON.stringify({ [count]: [null, "prints then fails", "prints then fails"] }),
  }, "read-release", builds, "3");
  assert.equal(failure.status, 1, failure.stderr);
  assert.equal(left("head/count-get.json"), null);
  assert.equal(left("head/count-get.json.refused"), "Error: failure after output\n".repeat(2));
  assert.equal(left("release-complete"), null);
  assert.equal(left("release-readings"), `started\n${row("base")}`);
  assert.equal(left("release-reading.tmp"), null);
});

test("a matching historical case is captured and counted in each release side's mode", { skip }, async (t) => {
  for (const mixed of [false, true]) await t.test(mixed ? "mixed" : "historical", (t) => {
    const { builds, base, head, job, called, left } = fixture(t);
    const env = { STAND_IN_TAG: base, STAND_IN_HISTORICAL: "prefill-f32", STAND_IN_CHECK_MODES: "1",
      ...(mixed && { STAND_IN_WITHOUT: base, STAND_IN_NATIVE: head }) };
    assert.equal(job(env, "build-release", builds, "v0.3.1", head).status, 0);
    const read = job({ ...env, STOP_AT: later() }, "read-release", builds, "3");
    assert.equal(read.status, 0, read.stderr);
    assert.equal(left("release-complete"), "finished");
    for (const [side, commit] of [["base", base], ["head", head]]) {
      assert.equal(left(`${side}/answers/prefill-f32.http`), "an answer");
      assert.ok(called().some((call) => call.startsWith(`${commit} --answers `) && call.endsWith("--historical-v031 prefill-f32")));
      assert.ok(called().includes(`${commit} --json --cases prefill-f32 --historical-v031 prefill-f32`));
    }
  });
});

test("release answer receipts follow completed capture groups and precede their figures", { skip }, (t) => {
  const { builds, base, head, job, called, left } = fixture(t);
  assert.equal(job({ STAND_IN_TAG: base }, "build-release", builds, "v0.3.1", head).status, 0);
  const turn = turnover.split(",")[0];
  const read = job({ STOP_AT: later(), STAND_IN_TURNOVER: turn }, "read-release", builds, "3");
  assert.equal(read.status, 0, read.stderr);
  assert.equal(left("release-answers"), "started\nbase historical\nhead historical\nbase kept\nhead kept\nbase turnover\nhead turnover\n");
  const calls = called();
  for (const [phase, group, row] of [["kept", kept.split(",").filter((name) => name !== "prefill-f32").join(","), "get"],
    ["turnover", turnover, turn]]) {
    for (const [side, commit] of [["base", base], ["head", head]]) {
      const capture = calls.indexOf(`${commit} --answers ${join(builds, side, "answers")} --cases ${group} --answer-digests ${RELEASE_ID}`);
      assert.ok(capture >= 0);
      assert.equal(calls[capture + 1], `record ${side} ${phase}`);
      assert.ok(calls.indexOf(`${commit} --json --cases ${row}`) > capture + 1);
    }
  }
  const failedCapture = calls.find((call) => call.startsWith(head + " --answers ") && call.endsWith(` --cases ${turnover} --answer-digests ${RELEASE_ID}`));
  assert.ok(failedCapture);
  const failed = job({
    STOP_AT: later(), STAND_IN_TURNOVER: turn,
    STAND_IN_DOES: JSON.stringify({ [failedCapture]: [null, "fails after answers"] }),
  }, "read-release", builds, "3");
  assert.equal(failed.status, 1, failed.stderr);
  assert.equal(left(`head/answers/${turn}.http`), "an answer");
  assert.equal(left("release-answers"), "started\nbase historical\nhead historical\nbase kept\nhead kept\nbase turnover\n");
  assert.equal(left("release-complete"), null);
});

test("a competing release writer and an ordinary read cannot erase release evidence", { skip }, (t) => {
  const { builds, base, head, job, called, left } = fixture(t);
  assert.equal(job({ STAND_IN_TAG: base }, "build-release", builds, "v0.3.1", head).status, 0);
  assert.equal(job({ STOP_AT: later() }, "read-release", builds, "3").status, 0);
  const before = called();
  const journal = left("release-readings");
  const locked = job({ STOP_AT: later(), STAND_IN_WRITER_LOCK: builds }, "read-release", builds, "3");
  assert.equal(locked.status, 1, locked.stderr);
  assert.match(locked.stderr, /another Request Cost writer holds this directory/);
  const lockedBuild = job({ STAND_IN_WRITER_LOCK: builds }, "build", builds);
  assert.equal(lockedBuild.status, 1, lockedBuild.stderr);
  assert.match(lockedBuild.stderr, /another Request Cost writer holds this directory/);
  const ordinary = job({ STOP_AT: later() }, "read", builds, "3");
  assert.equal(ordinary.status, 1, ordinary.stderr);
  assert.match(ordinary.stderr, /use the release commands with a release directory/);
  assert.equal(left("release-complete"), "finished");
  assert.equal(left("release-readings"), journal);
  assert.deepEqual(called(), before);
});

test("an ordinary build cannot claim a fresh path reserved during merge-base resolution", { skip }, (t) => {
  const { builds, head, left, releaseDuringMergeBase } = fixture(t);
  assert.ok(!existsSync(builds));
  const tag = "a".repeat(40);
  const ordinary = releaseDuringMergeBase(tag);
  assert.deepEqual(JSON.parse(left("release-pair.json") ?? "null"), { tag: "v0.3.1", base: tag, head });
  assert.equal(ordinary.status, 1, ordinary.stderr);
  assert.match(ordinary.stderr, /use the release commands with a release directory/);
  assert.equal(left("base/commit"), `${tag}\n`);
  assert.equal(left("seconds")?.trim().split("\n").length, 2);
});

test("a release build cannot claim a path used by an ordinary build before it locked it", { skip }, (t) => {
  const { builds, base, head, left, ordinaryAfterReleaseMkdir } = fixture(t);
  assert.ok(!existsSync(builds));
  const tag = "a".repeat(40);
  const release = ordinaryAfterReleaseMkdir(tag);
  assert.equal(release.status, 1, release.stderr);
  assert.match(release.stderr, /release build directory is no longer empty/);
  assert.equal(left("release-pair.json"), null);
  assert.equal(left("base/commit"), `${base}\n`);
  assert.equal(left("head/commit"), `${head}\n`);
  assert.equal(readdirSync(join(builds, "bin")).length, 4);
  assert.equal(left("seconds")?.trim().split("\n").length, 2);
});

test("a mistaken release read does not mark an ordinary directory", { skip }, (t) => {
  const { builds, job, left } = fixture(t);
  const build = job({}, "build", builds);
  assert.equal(build.status, 0, build.stderr);
  const refused = job({ STOP_AT: later() }, "read-release", builds, "3");
  assert.equal(refused.status, 1, refused.stderr);
  assert.match(refused.stderr, /read-release requires a release build directory/);
  assert.equal(left("release-writer.lock"), null);
  const ordinary = job({ STOP_AT: later() }, "read", builds, "3");
  assert.equal(ordinary.status, 0, ordinary.stderr);
});

test("release readings keep the originally bound probe across a temporary selector change", { skip }, (t) => {
  const { builds, base, head, job, left } = fixture(t);
  assert.equal(job({ STAND_IN_TAG: base }, "build-release", builds, "v0.3.1", head).status, 0);
  const read = job({
    STOP_AT: later(),
    STAND_IN_HEAD_SELECTOR: join(builds, "head", "commit"),
    STAND_IN_HEAD_COMMIT: head,
  }, "read-release", builds, "3");
  assert.equal(read.status, 0, read.stderr);
  assert.equal(left("head/commit"), `${head}\n`);
  assert.deepEqual(JSON.parse(left("head/count-get.json") ?? "null"), { call: `${head} --json --cases get` });
});

test("release readings refuse a changed probe or switch record before launching it", { skip }, async (t) => {
  for (const suffix of ["", ".own-http1"]) await t.test(suffix || "executable", (t) => {
    const { builds, base, head, job, called, left } = fixture(t);
    assert.equal(job({ STAND_IN_TAG: base }, "build-release", builds, "v0.3.1", head).status, 0);
    const read = job({
      STOP_AT: later(), STAND_IN_CHANGE_FILE: join(builds, "bin", head + suffix),
    }, "read-release", builds, "3");
    assert.equal(read.status, 1);
    assert.match(read.stderr, /The head probe no longer matches release collection/);
    assert.ok(called().includes(`${base} --json --cases get`));
    assert.ok(!called().includes(`${head} --json --cases get`));
    assert.equal(left("head/count-get.json"), null);
    assert.equal(left("release-complete"), null);
  });
});

test("hosted identical probes capture one set of observations without copying it", { skip }, (t) => {
  const { builds, head, job, called, left } = fixture(t);
  const built = job({}, "build", builds);
  assert.equal(built.status, 0, built.stderr);
  const read = job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical");
  assert.equal(read.status, 0, read.stderr);
  assert.equal(left("collection"), `single ${left("head/sha256")?.trim()} ${left("head/own-http1")}`);
  assert.deepEqual(called(), [`${head} --answers ${join(builds, "head", "answers")} --cases ${kept}`, `${head} --json --cases get`, `${head} --json --silent`]);
  assert.equal(left("base/count-get.json"), null);
  assert.notEqual(left("head/count-get.json"), null);
});

test("hosted distinct probes still capture two sets and clear the prior marker", { skip }, (t) => {
  const { builds, base, head, job, called, left } = fixture(t);
  const built = job({ STAND_IN_DIFFERS: head }, "build", builds);
  assert.equal(built.status, 0, built.stderr);
  writeFileSync(join(builds, "collection"), `single ${left("head/sha256")?.trim()} with\n`);
  const read = job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical");
  assert.equal(read.status, 0, read.stderr);
  assert.equal(left("collection"), `pair ${left("base/sha256")?.trim()} ${left("head/sha256")}`);
  assert.deepEqual(called().filter((call) => / --json --cases get(?: |$)/.test(call)), [`${base} --json --cases get --reach`, `${head} --json --cases get --reach`]);
});

test("each hosted part captures only its cases and keeps distinct probe readings paired", { skip }, (t) => {
  for (const part of ["kept", "turnover"]) {
    const { builds, base, head, job, called, left } = fixture(t);
    assert.equal(job({ STAND_IN_DIFFERS: head }, "build", builds).status, 0);
    const run = job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical", "--part", part);
    assert.equal(run.status, 0, run.stderr);
    assert.match(left("collection") ?? "", /^pair /);
    const group = part === "kept" ? kept : turnover;
    const name = part === "kept" ? "get" : "switch";
    assert.deepEqual(called(), [
      `${base} --answers ${join(builds, "base", "answers")} --cases ${group}`,
      `${head} --answers ${join(builds, "head", "answers")} --cases ${group}`,
      `${base} --json --cases ${name} --reach`,
      `${head} --json --cases ${name} --reach`,
      ...(part === "kept" ? [`${base} --json --silent`, `${head} --json --silent`] : []),
    ]);
    for (const side of ["base", "head"]) {
      assert.notEqual(left(`${side}/count-${name}.json`), null);
      assert.equal(left(`${side}/count-${part === "kept" ? "switch" : "get"}.json`), null);
    }
  }
});

test("a mistyped part refuses before capturing any answers", { skip }, (t) => {
  const { builds, job, called } = fixture(t);
  assert.equal(job({}, "build", builds).status, 0);
  const run = job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical", "--part", "both");
  assert.equal(run.status, 2, run.stderr);
  assert.deepEqual(called(), []);
});

test("rebuilding removes the hosted collection receipt before it can describe new build hashes", { skip }, (t) => {
  const { builds, head, job, left } = fixture(t);
  assert.equal(job({}, "build", builds).status, 0);
  assert.equal(job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical").status, 0);
  const original = left("head/sha256");
  assert.notEqual(left("collection"), null);
  assert.equal(job({ STAND_IN_DIFFERS: head }, "build", builds).status, 0);
  assert.notEqual(left("head/sha256"), original);
  assert.equal(left("collection"), null);
});

test("a retry replaces failed build records before selecting the hosted collection", { skip }, (t) => {
  const { builds, base, job, left } = fixture(t);
  assert.equal(job({}, "build", builds).status, 0);
  assert.notEqual(left("base/sha256"), null);
  assert.equal(job({ STAND_IN_FAILS: base }, "build", builds).status, 0);
  assert.match(left("base/unbuilt") ?? "", /the build failed/);
  assert.equal(left("base/sha256"), null, "a failed rebuild cannot leave the previous checksum");
  assert.equal(job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical").status, 0);
  assert.equal(left("collection"), `pair unbuilt ${left("head/sha256")}`);
  assert.equal(job({}, "build", builds).status, 0);
  assert.equal(left("collection"), null);
  assert.equal(left("base/unbuilt"), null, "a successful retry cannot inherit the failed marker");
  assert.equal(job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical").status, 0);
  assert.equal(left("collection"), `single ${left("head/sha256")?.trim()} with\n`);
});

for (const [name, spoil, expected] of [
  ["a missing probe", "missing-probe", /the head build has no executable probe/],
  ["a missing digest", "missing-digest", /the head probe does not match its build checksum/],
  ["a stale digest", "stale-digest", /the head probe does not match its build checksum/],
  ["a malformed capability record", "bad-capability", /identical probes do not have matching valid HTTP\/1 capability records/],
  ["different capability records", "different-capabilities", /identical probes do not have matching valid HTTP\/1 capability records/],
]) {
  test(`hosted reuse refuses ${name} before capture`, { skip }, (t) => {
    const { builds, base, head, job, called, left } = fixture(t);
    const built = job({}, "build", builds);
    assert.equal(built.status, 0, built.stderr);
    writeFileSync(join(builds, "collection"), `single ${left("head/sha256")?.trim()} with\n`);
    if (spoil === "missing-probe") rmSync(join(builds, "bin", head));
    if (spoil === "missing-digest") rmSync(join(builds, "head/sha256"));
    if (spoil === "stale-digest") writeFileSync(join(builds, "head/sha256"), `${"1".repeat(64)}\n`);
    if (spoil === "bad-capability") {
      for (const commit of [base, head]) writeFileSync(join(builds, "bin", `${commit}.own-http1`), "unknown\n");
    }
    if (spoil === "different-capabilities") writeFileSync(join(builds, "bin", `${head}.own-http1`), "without\n");
    const read = job({ STOP_AT: later() }, "read", builds, "3", "--reuse-identical");
    assert.equal(read.status, 1, read.stderr);
    assert.match(read.stderr, /** @type {RegExp} */ (expected));
    assert.deepEqual(called(), []);
    assert.equal(left("collection"), null);
  });
}

test("with no merge base job.sh fails, and builds nothing", { skip }, (t) => {
  const { builds, job } = fixture(t, { merged: false });
  const built = job({}, "build", builds);
  assert.equal(built.status, 1, built.stderr);
  assert.match(built.stdout, /^::error::the checkout is not the pull request's merge, or its parents have no merge base/m);
  assert.ok(!existsSync(builds), "something was made");
});

for (const failing of /** @type {const} */ (["base", "head"])) {
  test(`a build against ${failing} that fails leaves why, fails nothing, and that build is not run at all`, { skip }, (t) => {
    const made = fixture(t);
    const { builds, job, called, left, compared } = made;
    const other = failing === "base" ? "head" : "base";
    const built = job({ STAND_IN_FAILS: made[failing] }, "build", builds);
    assert.equal(built.status, 0, built.stderr);
    // The merge base and the merge's second parent, not the base's branch as it now is.
    assert.deepEqual([left("base/commit"), left("head/commit")], [`${made.base}\n`, `${made.head}\n`]);
    assert.deepEqual([left(`${failing}/unbuilt`), left(`${other}/unbuilt`)], ["the build failed, error: could not compile the probe\n", null]);
    // A build that built leaves its probe's checksum, and one that failed none.
    assert.deepEqual([left(`${failing}/sha256`), left(`${other}/sha256`)], [null, `${createHash("sha256").update("#!/bin/sh\n").digest("hex")}\n`]);
    assert.deepEqual(readdirSync(join(builds, "bin")).sort(), [made[other], `${made[other]}.own-http1`]);
    assert.match(built.stdout, new RegExp(`^::warning::the probe did not build against ${failing} ${made[failing]}$`, "m"));
    // A build that was stopped can have left a binary: it is still not run.
    writeFileSync(join(builds, "bin", made[failing]), "#!/bin/sh\n");
    chmodSync(join(builds, "bin", made[failing]), 0o755);
    const read = job({ STOP_AT: later() }, "read", builds, "3");
    assert.equal(read.status, 0, read.stderr);
    assert.deepEqual(called(), [`${made[other]} --answers ${join(builds, other, "answers")} --cases ${kept}`, `${made[other]} --json --cases get`, `${made[other]} --json --silent`]);
    assert.deepEqual([left(`${other}/count-get.json`), left(`${failing}/count-get.json`), left(`${failing}/count-get.json.refused`)], [`${JSON.stringify({ call: `${made[other]} --json --cases get` })}\n`, null, null]);
    const { markdown, status } = compared("Request path: measured");
    assert.equal(status, failing === "head" ? 1 : 0);
    assert.ok(markdown.includes(`the probe did not build against ${failing} (\`the build failed, error: could not compile the probe\`)`), markdown);
    assert.equal(markdown.includes("a change it no longer builds against"), failing === "head");
    assert.doesNotMatch(markdown, /Nothing compared:/);
  });
}

test("both successful builds leave the checksum of their own probe even in a path with a backslash", { skip }, (t) => {
  const { builds, head, job, left } = fixture(t, { escapedPath: true });
  const built = job({ STAND_IN_DIFFERS: head }, "build", builds);
  assert.equal(built.status, 0, built.stderr);
  const sum = (/** @type {string} */ text) => `${createHash("sha256").update(text).digest("hex")}\n`;
  assert.equal(left("base/sha256"), sum("#!/bin/sh\n"));
  assert.equal(left("head/sha256"), sum("#!/bin/sh\n# different probe\n"));
});

for (const [side, end, code, minimum, said] of /** @type {const} */ ([
  ["base", "STAND_IN_WAITS", 124, 1, /build got TERM/],
  ["head", "STAND_IN_HANGS", 137, 11, /build waiting/],
  ["head", "STAND_IN_EXITS_124", 124, null, /exiting 124/],
  ["base", "STAND_IN_KILLS", 137, null, /another process sent KILL/],
])) {
  test(`a build on ${side} (${end}) reports status ${code} and seconds to the real verdict`, { skip }, (t) => {
    const made = fixture(t);
    const { builds, job, left, compared } = made;
    const built = job({ REQUEST_COST_BUILD_LIMIT: "1", [end]: made[side] }, "build", builds);
    assert.equal(built.status, 0, built.stderr);
    assert.match(built.stdout, said);
    const record = String(left(`${side}/unbuilt`));
    const found = new RegExp(`^the build ended with status ${code} after (\\d+) s \\(limit 1 s\\)\\n$`).exec(record);
    assert.ok(found, record);
    // Independent exits do not bound elapsed time: the caller might be scheduled late.
    if (minimum !== null) assert.ok(Number(found[1]) >= minimum, record);
    assert.equal(left(`${side}/sha256`), null);
    const { markdown, status } = compared("Request path: measured");
    assert.equal(status, 1);
    assert.ok(markdown.includes(`**Nothing compared:** no probe from ${side} (\`${record.trim()}\`).`), markdown);
    assert.match(markdown, /may be run again/);
    assert.doesNotMatch(markdown, /a change it no longer builds against/);
  });
}

test("a turnover capture that spends the shared cutoff leaves all prior hosted evidence on both sides", { skip }, (t) => {
  const { builds, base, head, job, called, left } = fixture(t, { realPlan: true });
  assert.equal(job({}, "build", builds).status, 0);
  const read = job({ STOP_AT: "101" }, "read", builds, "3");
  assert.equal(read.status, 0, read.stderr);
  const old = readings().filter(({ expect }) => !cases[expect.case]?.turnover);
  const answer = (/** @type {string} */ commit, /** @type {string} */ side, /** @type {string} */ group) => `${commit} --answers ${join(builds, side, "answers")} --cases ${group}`;
  assert.deepEqual(called(), [
    answer(base, "base", kept), answer(head, "head", kept),
    ...old.flatMap(({ options }) => [base, head].map((commit) => [commit, ...options].join(" "))),
    answer(base, "base", turnover),
  ]);
  for (const side of ["base", "head"]) {
    for (const name of kept.split(",")) assert.equal(left(`${side}/answers/${name}.http`), "an answer");
    for (const { file } of old) assert.ok(left(`${side}/${file}`), `${side}/${file}`);
    for (const name of turnover.split(",")) {
      for (const kind of ["count", "allocations"]) {
        const file = `${side}/${kind}-${name}.json`;
        assert.equal(left(file), null);
        assert.equal(left(`${file}.refused`), "not attempted, the job's time for readings was spent\n");
      }
    }
  }
});

test("a run the kit refuses is taken again, once, with why kept, and a run that gave its output is not taken again", { skip }, (t) => {
  const { builds, base, head, job, called, left, compared } = fixture(t);
  const built = job({ STAND_IN_WITHOUT: base }, "build", builds);
  assert.equal(built.status, 0);
  // Two builds whose probes are the same bytes leave the same checksum, which the log gives.
  const sum = `${createHash("sha256").update("#!/bin/sh\n").digest("hex")}\n`;
  assert.deepEqual([left("base/sha256"), left("head/sha256")], [sum, sum]);
  for (const side of ["base", "head"]) assert.match(built.stdout, new RegExp(`^the probe built against ${side}: sha256 ${sum.trim()}$`, "m"));
  const refused = `${head} --json --cases get`;
  const read = job({ STOP_AT: later(), STAND_IN_DOES: JSON.stringify({ [refused]: ["refuses"] }) }, "read", builds, "3");
  assert.equal(read.status, 0, read.stderr);
  assert.deepEqual(called(), [
    `${base} --answers ${join(builds, "base", "answers")} --cases ${kept}`,
    `${head} --answers ${join(builds, "head", "answers")} --cases ${kept}`,
    `${base} --json --cases get`,
    refused,
    refused,
    `${base} --json --silent`,
    `${head} --json --silent`,
  ]);
  // The second attempt's output, the first's reason and nothing else of either.
  assert.equal(left("head/count-get.json"), `${JSON.stringify({ call: refused })}\n`);
  assert.equal(left("head/count-get.json.refused"), "Error: not a count: the stand-in refuses\n");
  assert.deepEqual([left("base/own-http1"), left("head/own-http1")], ["without\n", "with\n"]);
  assert.match(compared().markdown, /^- `count-get\.json` on head: `not a count: the stand-in refuses`$/m);
  assert.deepEqual(readdirSync(join(builds, "head")).sort(), ["answers", "build.log", "commit", "count-get.json", "count-get.json.refused", "idle-silent-1.json", "own-http1", "sha256"]);
  assert.deepEqual(readdirSync(join(builds, "base")).sort(), ["answers", "build.log", "commit", "count-get.json", "idle-silent-1.json", "own-http1", "sha256"]);
});

for (const skipHead of ["without an executable", "with unbuilt", "past the cutoff", "without an executable past the cutoff"]) {
  test(`a second read ${skipHead} leaves no evidence from the first read`, { skip }, (t) => {
    const { builds, base, head, job, called, left } = fixture(t);
    assert.equal(job({}, "build", builds).status, 0);
    const count = `${head} --json --cases get`;
    const first = job({ STOP_AT: later(), STAND_IN_DOES: JSON.stringify({ [count]: ["refuses"] }) }, "read", builds, "3");
    assert.equal(first.status, 0, first.stderr);
    assert.equal(left("head/answers/get.http"), "an answer");
    assert.ok(left("head/count-get.json"));
    assert.ok(left("head/idle-silent-1.json"));
    assert.equal(left("head/count-get.json.refused"), "Error: not a count: the stand-in refuses\n");
    assert.equal(left("head/own-http1"), "with\n");
    writeFileSync(join(builds, "head/answers/get-own.unsupported"), "an old refusal\n");
    writeFileSync(join(builds, "head/idle-silent-1.json.said"), "an interrupted write\n");
    writeFileSync(join(builds, "head/notes"), "leave unrelated files alone\n");
    const control = (/** @type {string} */ side, /** @type {string} */ file) => `keep ${skipHead.startsWith("without an executable past") ? "both" : side} ${file}\n`;
    for (const side of ["base", "head"]) for (const file of ["control.http", "control.unsupported"]) {
      writeFileSync(join(builds, side, "answers", file), control(side, file));
    }
    const noExecutable = skipHead.startsWith("without an executable");
    if (noExecutable) rmSync(join(builds, "bin", head));
    if (skipHead === "with unbuilt") writeFileSync(join(builds, "head/unbuilt"), "the probe did not build\n");
    const cutoff = skipHead.endsWith("past the cutoff");
    const before = called().length;
    const second = job({ STOP_AT: later(cutoff ? -1 : 3600) }, "read", builds, "3");
    assert.equal(second.status, 0, second.stderr);
    assert.doesNotMatch(second.stdout + second.stderr, /the two builds answer the same|control\.(?:http|unsupported)/);
    assert.deepEqual(called().slice(before), cutoff ? [] : [`${base} --answers ${join(builds, "base", "answers")} --cases ${kept}`, `${base} --json --cases get`, `${base} --json --silent`]);
    for (const file of ["answers/get.http", "answers/get-own.unsupported", "count-get.json", "idle-silent-1.json", "idle-silent-1.json.said"]) assert.equal(left(`head/${file}`), null, file);
    assert.equal(left("head/count-get.json.refused"), cutoff && !noExecutable ? "not attempted, the job's time for readings was spent\n" : null);
    assert.equal(left("head/own-http1"), cutoff && !noExecutable ? "with\n" : null);
    if (cutoff) {
      assert.equal(left("base/answers/get.http"), null);
      assert.equal(left("base/count-get.json"), null);
    }
    for (const side of ["base", "head"]) for (const file of ["control.http", "control.unsupported"]) {
      assert.equal(left(`${side}/answers/${file}`), control(side, file));
    }
    assert.equal(left("head/notes"), "leave unrelated files alone\n");
    assert.equal(left("head/commit"), `${head}\n`);
    assert.match(String(left("head/build.log")), /built /);
    assert.equal(left("head/unbuilt"), skipHead === "with unbuilt" ? "the probe did not build\n" : null);
  });
}

test("a run stopped when the time is spent leaves none of what it had printed, and no run starts after it", { skip }, (t) => {
  const { builds, base, job, called, left } = fixture(t);
  assert.equal(job({}, "build", builds).status, 0);
  const hung = `${base} --json --cases get`;
  const read = job({ STOP_AT: later(4), STAND_IN_DOES: JSON.stringify({ [hung]: ["exits on TERM", "exits on TERM"] }) }, "read", builds, "3");
  assert.equal(read.status, 0, read.stderr);
  // Stopped with part of a line printed: no file, so no figure, and it is not taken again.
  assert.equal(left("base/count-get.json"), null);
  assert.match(String(left("base/count-get.json.refused")), /^Error: the reading ended with status 124 after \d+ s \(limit [1-4] s\)\n$/);
  assert.deepEqual(called().slice(2), [hung]);
  for (const file of ["head/count-get.json", "base/idle-silent-1.json", "head/idle-silent-1.json"]) {
    assert.deepEqual([left(file), left(`${file}.refused`)], [null, "not attempted, the job's time for readings was spent\n"], file);
  }
});

test("explicit diagnostics run only the observer-on idle plan on both builds and leave the required readings intact", { skip }, (t) => {
  const { builds, base, head, job, called, left } = fixture(t);
  assert.equal(job({ STAND_IN_DIFFERS: head }, "build", builds).status, 0);
  const env = { STOP_AT: later() };
  assert.equal(job(env, "read", builds, "3").status, 0);
  const required = called();
  const off = ["base", "head"].map((side) => left(`${side}/idle-silent-1.json`));
  assert.ok(off.every(Boolean));
  assert.equal(left("base/idle-allocator-silent-1.json"), null);
  const directory = join(builds, "fresh diagnostics");
  const diagnose = job(env, "diagnose", builds, "3", directory);
  assert.equal(diagnose.status, 0, diagnose.stderr);
  assert.deepEqual(called().slice(required.length), allocatorPlan.flatMap(({ options }) => [base, head].map((commit) => [commit, ...options].join(" "))));
  const report = allocatorReport(directory);
  assert.equal(report.status, 0, report.markdown);
  assert.match(report.markdown, /Every diagnostic pair is present/);
  assert.equal(report.markdown.split("\n")[0], `## Idle allocator diagnostics: \`${head.slice(0, 9)}\` and \`${base.slice(0, 9)}\``);
  assert.deepEqual(["base", "head"].map((side) => left(side + "/idle-silent-1.json")), off);
  assert.equal(left("base/idle-allocator-silent-1.json"), null);

  // Seed the former locations with valid receipts, then point the build record at an absent
  // executable. Neither those old files nor the old complete directory may supply a new pair.
  for (const side of ["base", "head"]) for (const { file } of allocatorPlan) {
    copyFileSync(join(directory, side, file), join(builds, side, file));
  }
  assert.equal(allocatorReport(builds).status, 1);
  writeFileSync(join(builds, "head", "commit"), "f".repeat(40) + "\n");
  const before = called();
  const reused = job(env, "diagnose", builds, "3", directory);
  assert.equal(reused.status, 1, reused.stderr);
  assert.match(reused.stderr, /give a new diagnostic directory/);
  assert.deepEqual(allocatorReport(directory), report);
  const next = join(builds, "missing executable");
  const absent = job(env, "diagnose", builds, "3", next);
  assert.equal(absent.status, 1, absent.stderr);
  assert.match(absent.stderr, /no executable probe for head/);
  assert.equal(allocatorReport(next).status, 1);
  assert.ok(!existsSync(join(next, "complete")));
  assert.deepEqual(called(), before);
});

for (const failure of ["replaced executable", "missing checksum"]) {
  test(`diagnostics do not launch either probe with a ${failure} on head`, { skip }, (t) => {
    const { builds, head, job, called } = fixture(t);
    assert.equal(job({}, "build", builds).status, 0);
    // Base is valid. Resolve and check head before letting even the base probe run.
    if (failure === "replaced executable") {
      writeFileSync(join(builds, "bin", head), "#!/bin/sh\n# replacement probe\n");
    } else {
      rmSync(join(builds, "head", "sha256"));
    }
    const directory = join(builds, "refused diagnostics");
    const result = job({ STOP_AT: later() }, "diagnose", builds, "3", directory);
    assert.equal(result.status, 1, result.stderr);
    assert.match(result.stderr, failure === "replaced executable" ? /probe checksum does not match the build for head/ : /no build checksum for head/);
    assert.deepEqual(called(), []);
    assert.equal(allocatorReport(directory).status, 1);
  });
}

test("diagnostics do not run either probe when one side was skipped by the build", { skip }, (t) => {
  const { builds, base, head, job, called } = fixture(t);
  assert.equal(job({ STAND_IN_FAILS: head }, "build", builds).status, 0);
  // A failed build may leave an executable. The unbuilt marker still makes it ineligible.
  copyFileSync(join(builds, "bin", base), join(builds, "bin", head));
  chmodSync(join(builds, "bin", head), 0o755);
  const directory = join(builds, "skipped diagnostics");
  const result = job({ STOP_AT: later() }, "diagnose", builds, "3", directory);
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, /no executable probe for head/);
  assert.deepEqual(called(), []);
  assert.equal(allocatorReport(directory).status, 1);
});

test("interrupting diagnostics after the last JSON cannot publish a complete pair", { skip }, (t) => {
  const { builds, head, job } = fixture(t);
  assert.equal(job({}, "build", builds).status, 0);
  const directory = join(builds, "interrupted diagnostics");
  const last = allocatorPlan.at(-1);
  assert.ok(last);
  const call = [head, ...last.options].join(" ");
  const result = job({
    STOP_AT: later(),
    STAND_IN_DOES: JSON.stringify({ [call]: ["", "", "interrupts diagnostics"] }),
  }, "diagnose", builds, "3", directory);
  assert.equal(result.signal, "SIGTERM", result.stderr);
  for (const side of ["base", "head"]) for (const { file } of allocatorPlan) {
    assert.equal(JSON.parse(readFileSync(join(directory, side, file), "utf8")).kind, "idle-allocator");
  }
  assert.ok(!existsSync(join(directory, "complete")));
  const report = allocatorReport(directory);
  assert.equal(report.status, 1);
  assert.match(report.markdown, /No valid completion record/);
});

test("a reading that exits 124 early records its status and seconds and is taken again", { skip }, (t) => {
  const { builds, head, job, left, compared } = fixture(t);
  assert.equal(job({ STAND_IN_DIFFERS: head }, "build", builds).status, 0);
  const call = `${head} --json --cases get`;
  const read = job({ STOP_AT: later(), STAND_IN_DOES: JSON.stringify({ [call]: ["exits 124"] }) }, "read", builds, "3");
  assert.equal(read.status, 0, read.stderr);
  const record = String(left("head/count-get.json.refused"));
  const found = /^Error: (the reading ended with status 124 after \d+ s \(limit 120 s\))\n$/.exec(record);
  assert.ok(found, record);
  assert.equal(left("head/count-get.json"), `${JSON.stringify({ call })}\n`);
  assert.ok(compared().markdown.includes(`- \`count-get.json\` on head: \`${found[1]}\`\n`));
});

for (const [how, code, grace] of /** @type {const} */ ([["exits on TERM", 124, 0], ["ignores TERM", 137, 10]])) {
  test(`a run that ${how} when the time is spent leaves no figure, and no run starts after it`, { skip }, (t) => {
    const { builds, base, head, job, called, left, compared } = fixture(t);
    assert.equal(job({ STAND_IN_DIFFERS: head }, "build", builds).status, 0);
    const hung = `${base} --json --cases get`;
    const read = job({ STOP_AT: later(4), STAND_IN_DOES: JSON.stringify({ [hung]: [how, how] }) }, "read", builds, "3");
    assert.equal(read.status, 0, read.stderr);
    // Stopped with part of a line printed: no file, so no figure, and it is not taken again.
    assert.equal(left("base/count-get.json"), null);
    const record = String(left("base/count-get.json.refused"));
    const found = new RegExp(`^Error: (the reading ended with status ${code} after (\\d+) s \\(limit ([1-4]) s\\))\\n$`).exec(record);
    assert.ok(found, record);
    assert.ok(Number(found[2]) >= Number(found[3]) + grace, record);
    assert.ok(compared().markdown.includes(`- \`count-get.json\` on base: \`${found[1]}\`\n`));
    assert.deepEqual(called().slice(2), [hung]);
    for (const file of ["head/count-get.json", "base/idle-silent-1.json", "head/idle-silent-1.json"]) {
      assert.deepEqual([left(file), left(`${file}.refused`)], [null, "not attempted, the job's time for readings was spent\n"], file);
    }
  });
}
