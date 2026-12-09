// Tests for round.mjs: node --test bench/fullstack/round.test.mjs (npm run check runs it).
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";
import { chmodSync, closeSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, readlinkSync, renameSync, rmdirSync, rmSync, symlinkSync, writeFileSync, writeSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { test } from "node:test";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { allApps as apps } from "./apps.mjs";
import { admitCount, beginCount, checkCountCollection, countFinish, countIdentity, readCount } from "./count-admission.mjs";
import { acknowledgments, countRow, measurePerfCounts, parsePerCpuCounts, parsePerfCounts, passEvents, perfCountArgs, perfProbeArgs, PROBE_SETS, probeVerdict, runBounded, selectedCpus, UnconfirmedPerf } from "./count-perf.mjs";
import { maxPasses } from "./passes.mjs";
import { roundsIn } from "./trend.mjs";
import { appendLine, browserSuite, buildBudgetMinutes, buildStep, buildsLeft, calls, clearAfterCustody, compiledFirst, countHalt, countProgressSnapshot, countRestartError, fixtureError, fullstackHours, hostOnlyFile, hoursFor, launchLock, mayStart, outputReleaseMs, ownsLaunch, quote, relaunchCustody, relaunchError, releaseLaunch, resumeAt, roundNameError, roundOutputTarArgs, runSteps, snapshotsEnded, startMinutes, startSettled, startUnit, steps, stepsUntil, superviseCall, takeLaunch, unit, unitSnapshot, uploadedSourceDirty } from "./round.mjs";
import { launchGuard } from "./round.mjs";

test("a new round starts at its first step, or at from", () => {
  assert.deepEqual(resumeAt(""), { ended: null, skip: null, app: null, next: "cold-start", boots: 0, built: [] });
  assert.equal(resumeAt("", "count").next, "count");
});

test("a round that restarted in a step skips it and goes on from the next", () => {
  const progress = ["t start cold-start", "t end cold-start", "t start fixture", ""].join("\n");
  assert.deepEqual(resumeAt(progress), { ended: null, skip: "fixture", app: null, next: "api", boots: 0, built: [] });
});

test("a round that restarted between steps skips nothing", () => {
  assert.deepEqual(resumeAt("t start cold-start\nt end cold-start\n"), { ended: null, skip: null, app: null, next: "fixture", boots: 0, built: [] });
});

test("starts are counted, and a restart in the browser step goes on with the builds", () => {
  const progress = ["t boot", "t start count", "t boot", "t start browser"].join("\n");
  assert.deepEqual(resumeAt(progress, "count"), { ended: null, skip: "browser", app: null, next: "build", boots: 2, built: [] });
});

test("a restart in the build step goes on there, skipping the app that was building and those before it", () => {
  const progress = ["t boot", "t start build", "t build corten", "t build leptos", "t boot", "t start build", "t build topcoat", "t boot"].join("\n");
  assert.deepEqual(resumeAt(progress, "build"), { ended: null, skip: "build", app: "topcoat", next: "build", boots: 3, built: ["corten", "leptos", "topcoat"] });
  assert.deepEqual(resumeAt("t start build\n", "build"), { ended: null, skip: null, app: null, next: "build", boots: 0, built: [] });
  assert.equal(resumeAt("t start build\nt build corten\nt end build\n", "build").next, null, "a finished build step leaves the summary");
});

test("the builds left are the build calls' apps not yet started, in their order", () => {
  const all = calls("r13", "10", ["nextjs", "corten", "django", "gin"], ["u1", "u2", "u3", "u4"]);
  assert.deepEqual(buildsLeft(all, []), ["corten", "gin", "nextjs", "django"]);
  assert.deepEqual(buildsLeft(all, ["corten", "nextjs"]), ["gin", "django"]);
  assert.deepEqual(buildsLeft(all, ["corten", "gin", "nextjs", "django"]), []);
});

/**
 * The build step run with recording effects: `outcomes` is each app's call result (by default it
 * ends with 0), and `clock` the minutes the step has run as each app's turn comes.
 * @param {string[]} built
 * @param {Record<string, { stopped?: string, code?: number | null }>} [outcomes]
 * @param {number[]} [clock]
 */
async function runBuilds(built, outcomes = {}, clock = []) {
  const all = calls("r13", "10", ["nextjs", "corten", "django", "gin"], ["u1", "u2", "u3", "u4"]);
  /** @type {string[]} */
  const log = [];
  let turn = 0;
  await buildStep(all, built, {
    minutes: () => clock[turn++] ?? 0,
    call: async (limit, args) => {
      const app = String(args.at(-1));
      assert.ok(built.includes(app), `${app} is in built while it builds`);
      log.push(`call ${app} ${limit}`);
      return { stopped: outcomes[app]?.stopped ?? null, code: outcomes[app]?.code === undefined ? 0 : outcomes[app].code ?? null };
    },
    progress: (what) => log.push(`progress ${what}`),
    skip: (step, why) => log.push(`skip ${step}: ${why}`),
    reset: () => log.push("reset"),
  });
  return { log, built };
}

test("the build step builds each app in turn, recording each before it starts", async () => {
  const { log, built } = await runBuilds([]);
  assert.deepEqual(log, ["corten", "gin", "nextjs", "django"].flatMap((app) => [`progress build ${app}`, `call ${app} 90`]));
  assert.deepEqual(built, ["corten", "gin", "nextjs", "django"]);
});

test("the build step skips the apps whose builds started before a restart", async () => {
  const { log } = await runBuilds(["corten", "gin"]);
  assert.deepEqual(log, ["progress build nextjs", "call nextjs 90", "progress build django", "call django 90"]);
});

test("the build step starts no build past its budget and names the apps it did not build", async () => {
  const { log, built } = await runBuilds([], {}, [0, buildBudgetMinutes, buildBudgetMinutes + 1]);
  assert.deepEqual(log, [
    "progress build corten", "call corten 90",
    "progress build gin", "call gin 90",
    `skip build: the builds ran past ${buildBudgetMinutes} minutes, so these were not built: nextjs, django`,
  ]);
  assert.deepEqual(built, ["corten", "gin"]);
});

test("a build stopped at its limit skips its app alone, asks for a clean slate and goes on", async () => {
  const { log } = await runBuilds([], { gin: { stopped: "build.mjs r13 gin ran past 90 minutes" } });
  assert.deepEqual(log.slice(2, 6), [
    "progress build gin", "call gin 90",
    "skip build: build.mjs r13 gin ran past 90 minutes (gin; the next app's build goes on)", "reset",
  ]);
  assert.deepEqual(log.slice(6), ["progress build nextjs", "call nextjs 90", "progress build django", "call django 90"]);
});

test("a build.mjs that exits with an error or is killed skips that app's results and goes on", async () => {
  const { log } = await runBuilds([], { corten: { code: 2 }, nextjs: { code: null } });
  assert.deepEqual(log.filter((l) => l.startsWith("skip") || l === "reset"), [
    "skip build: build.mjs exited with 2 for corten, so its results may be missing; the next app's build goes on", "reset",
    "skip build: build.mjs was killed by a signal for nextjs, so its results may be missing; the next app's build goes on", "reset",
  ]);
  assert.equal(log.filter((l) => l.startsWith("call")).length, 4);
});

/**
 * run-all.mjs's steps from count through the builds, run with recording effects: `outcome` is each
 * call's result by its script (by default it ends with 0).
 * @param {(script: string) => { stopped?: string | null, code?: number | null, live?: boolean } | Promise<{ stopped?: string | null, code?: number | null, live?: boolean }>} [outcome]
 * @param {string} [from] the first step
 */
async function runRound(outcome = () => ({}), from = "count") {
  const all = calls("r13", "10", ["corten", "gin"], ["u1", "u2"]);
  /** @type {string[]} */
  const log = [];
  const run = runSteps(stepsUntil(from, "build").steps, all, {
    call: async (limit, args) => {
      log.push(`call ${args[0]}`);
      const r = await outcome(args[0]);
      return { stopped: r.stopped ?? null, code: r.code === undefined ? 0 : r.code, live: r.live ?? false };
    },
    progress: (what) => log.push(`progress ${what}`),
    skip: (step, why) => log.push(`skip ${step}: ${why}`),
    reset: () => log.push("reset"),
    build: async () => { log.push("build"); },
    open: async (step) => { log.push(`open ${step}`); return null; },
    close: (step) => log.push(`close ${step}`),
    linux: true,
    clock: () => 0,
    summary: ["summarize.mjs", "r13"],
    done: () => log.push("done"),
  });
  return { run, log };
}

test("a count call that exits 4, or is stopped or killed before count.mjs saw its perfs end, ends the round: no later call, step, clean slate or summary, and no finish", async () => {
  assert.equal(countHalt({ stopped: null, code: 4 }), "count.mjs exited 4: a perf it started was not seen to end");
  assert.match(countHalt({ stopped: "count.mjs printed nothing for 60 minutes, so it was stopped", code: null }) ?? "", /^count\.mjs printed nothing for 60 minutes, so it was stopped, before count\.mjs saw every perf it started end$/);
  assert.match(countHalt({ stopped: "count.mjs ran longer than 70 minutes, so it was stopped", code: 0 }) ?? "", /ran longer than 70 minutes/);
  assert.match(countHalt({ stopped: null, code: null }) ?? "", /killed by a signal/);
  // An exit count.mjs makes after it saw its perfs end does not.
  for (const code of [0, 1, 2]) assert.equal(countHalt({ stopped: null, code }), null, String(code));
  for (const result of [{ code: 4 }, { stopped: "count.mjs printed nothing for 60 minutes, so it was stopped", code: null }, { code: null }]) {
    const { run, log } = await runRound((script) => (script === "count.mjs" ? result : {}));
    await assert.rejects(run, /the round stopped in its count step/, JSON.stringify(result));
    assert.deepEqual(log.slice(0, 3), ["progress start count", "open count", "call count.mjs"], JSON.stringify(result));
    assert.equal(log.length, 4, log.join("\n"));
    assert.match(log[3], /^skip count: .*, so the round stops here and nothing more runs on this host$/);
    for (const after of ["reset", "progress end count", "call conform.mjs", "progress start conform", "build", "progress start summary", "call summarize.mjs", "done", "progress finished"]) assert.ok(!log.includes(after), `${after} after ${JSON.stringify(result)}`);
  }
  // A settled ordinary failure stops too, without classifying it as an unconfirmed perf.
  const failed = await runRound((script) => (script === "count.mjs" ? { code: 1 } : {}));
  await assert.rejects(failed.run, /count\.mjs exited with 1; the round stopped in its count step/);
  assert.deepEqual(failed.log, ["progress start count", "open count", "call count.mjs"]);
  {
    const code = 0;
    const { run, log } = await runRound((script) => (script === "count.mjs" ? { code } : {}));
    await run;
    assert.deepEqual(log.filter((l) => l.startsWith("progress") || l.startsWith("call") || l === "build" || l === "done"), [
      "progress start count", "call count.mjs", "progress end count", "progress start conform", "call conform.mjs", "progress end conform",
      "progress start browser", "call parity.mjs", "call look.mjs", "call bytes.mjs", "call browser.mjs", "progress end browser",
      "progress start build", "build", "progress end build", "progress start summary", "call summarize.mjs", "done", "progress finished",
    ], String(code));
  }
  // Another step's call stopped at its limit skips the rest of that step alone and asks for a clean slate, as before.
  const { run, log } = await runRound((script) => (script === "look.mjs" ? { stopped: "look.mjs ran longer than 15 minutes, so it was stopped", code: null } : {}));
  await run;
  assert.deepEqual(log.slice(log.indexOf("call look.mjs"), log.indexOf("call look.mjs") + 4), ["call look.mjs", "skip browser: look.mjs ran longer than 15 minutes, so it was stopped", "reset", "close browser"]);
  assert.ok(log.includes("progress finished"));
});

test("a call left running after its stop, in any step, ends the round: no clean slate, later call, step or summary", async () => {
  // A call before the count step that never exits after TERM and KILL, through superviseCall itself.
  const stuckCall = async () => {
    const stuck = fakeChild();
    return superviseCall(/** @type {any} */ (stuck), { label: "run-ssr.mjs", limitMs: 0, idleMs: Infinity, tickMs: 10, graceMs: 20, releaseMs: 20, write: () => {}, signalGroup: () => {} });
  };
  const first = await stuckCall();
  assert.equal(first.live, true);
  const { run, log } = await runRound(async (script) => (script === "run-ssr.mjs" ? stuckCall() : {}), "fixture");
  await assert.rejects(run, /run-ssr\.mjs was still running .* after it was stopped.*; the round stopped in its fixture step/);
  assert.match(log.at(-1) ?? "", /^skip fixture: run-ssr\.mjs ran longer than 0 minutes, so it was stopped; run-ssr\.mjs was still running .*, so the round stops here and nothing more runs on this host$/);
  for (const after of ["reset", "progress end fixture", "progress start api", "call count.mjs", "progress start count", "call summarize.mjs", "done", "progress finished"]) assert.ok(!log.includes(after), `${after} after a live call\n${log.join("\n")}`);
  // In the browser step and in the summary too.
  const browser = await runRound((script) => (script === "look.mjs" ? { stopped: "look.mjs was still running", code: null, live: true } : {}));
  await assert.rejects(browser.run, /the round stopped in its browser step/);
  assert.ok(!browser.log.includes("reset") && !browser.log.includes("call bytes.mjs") && !browser.log.includes("call summarize.mjs"));
  const summary = await runRound((script) => (script === "summarize.mjs" ? { stopped: "summarize.mjs was still running", code: null, live: true } : {}));
  await assert.rejects(summary.run, /the round stopped in its summary step/);
  assert.ok(!summary.log.includes("done") && !summary.log.includes("progress finished"));
  // The control: a call stopped and seen to exit skips the rest of its step, asks for a clean slate and goes on.
  const exited = await runRound((script) => (script === "run-ssr.mjs" ? { stopped: "run-ssr.mjs ran longer than 5 minutes, so it was stopped", code: null } : {}), "fixture");
  await exited.run;
  assert.ok(exited.log.includes("reset") && exited.log.includes("call count.mjs") && exited.log.includes("progress finished"));
});

test("a build left running after its stop ends the round; one stopped and seen to exit skips its app alone", async () => {
  const { log, run } = (() => {
    const all = calls("r13", "10", ["corten", "gin"], ["u1", "u2"], ["django"]);
    /** @type {string[]} */
    const log = [];
    return { log, run: buildStep(all, [], {
      minutes: () => 0,
      call: async (limit, args) => { log.push(`call ${args.at(-1)}`); return args.at(-1) === "gin" ? { stopped: "build.mjs r13 gin was still running", code: null, live: true } : { stopped: null, code: 0 }; },
      progress: (what) => log.push(`progress ${what}`),
      skip: (step, why) => log.push(`skip ${step}: ${why}`),
      reset: () => log.push("reset"),
    }) };
  })();
  await assert.rejects(run, /the round stopped in its build step/);
  assert.deepEqual(log.slice(-2), ["call gin", "skip build: build.mjs r13 gin was still running, so the round stops here and nothing more runs on this host"]);
  assert.ok(!log.includes("reset"));
});

test("a call whose output is released after its exit ends the round in any step: no clean slate and no next build beside what held it", async () => {
  // Through superviseCall itself: the call exits (0 or an error) while something it started holds its output.
  const heldCall = async (/** @type {string} */ label, /** @type {number} */ code) => {
    const held = fakeChild();
    const run = superviseCall(/** @type {any} */ (held), { label, limitMs: Infinity, idleMs: Infinity, releaseMs: 20, write: () => {}, signalGroup: () => assert.fail("no group signal after the exit") });
    held.exitCode = code; held.emit("exit", code, null);
    return run;
  };
  // The build step: the first app's build is released after its exit; the next app's build does not start.
  for (const code of [0, 1]) {
    const all = calls("r13", "10", ["corten", "gin"], ["u1", "u2"]);
    /** @type {string[]} */
    const log = [];
    const run = buildStep(all, [], {
      minutes: () => 0,
      call: async (limit, args) => { log.push(`call ${args.at(-1)}`); return args.at(-1) === "corten" ? heldCall("build.mjs", code) : { stopped: null, code: 0 }; },
      progress: (what) => log.push(`progress ${what}`),
      skip: (step, why) => log.push(`skip ${step}: ${why}`),
      reset: () => log.push("reset"),
    });
    const outcome = await run.then(() => "resolved", (e) => e);
    assert.ok(!log.includes("call gin"), `build B started beside what held build A's output (exit ${code}):\n${log.join("\n")}`);
    assert.match(String(outcome), /the round stopped in its build step/, String(code));
    assert.deepEqual(log, ["progress build corten", "call corten", `skip build: build.mjs exited ${code} but its output stayed open 0 s after, so it was released, so the round stops here and nothing more runs on this host`], String(code));
  }
  const released = await heldCall("build.mjs", 0);
  assert.equal(released.live, true);
  assert.match(released.stopped ?? "", /^build\.mjs exited 0 but its output stayed open 0 s after, so it was released$/);
  // Another step: no clean slate, later call, step or summary.
  const { run, log } = await runRound(async (script) => (script === "look.mjs" ? heldCall("look.mjs", 0) : {}));
  await assert.rejects(run, /the round stopped in its browser step/);
  for (const after of ["reset", "call bytes.mjs", "progress end browser", "build", "call summarize.mjs", "done", "progress finished"]) assert.ok(!log.includes(after), `${after} after a released call\n${log.join("\n")}`);
  // A count's release still names count.mjs's own halt.
  const count = await runRound(async (script) => (script === "count.mjs" ? heldCall("count.mjs", 4) : {}));
  await assert.rejects(count.run, /count\.mjs exited 4: a perf it started was not seen to end; the round stopped in its count step/);
  // The control: an exit whose output closes goes on to the next app's build.
  const all = calls("r13", "10", ["corten", "gin"], ["u1", "u2"]);
  /** @type {string[]} */
  const clean = [];
  await buildStep(all, [], {
    minutes: () => 0,
    call: async (limit, args) => {
      clean.push(`call ${args.at(-1)}`);
      const child = fakeChild();
      const run = superviseCall(/** @type {any} */ (child), { label: "build.mjs", limitMs: Infinity, idleMs: Infinity, releaseMs: 5000, write: () => {}, signalGroup: () => {} });
      child.exitCode = 0; child.emit("exit", 0, null); child.emit("close", 0, null);
      return run;
    },
    progress: () => {},
    skip: (step, why) => clean.push(`skip ${step}: ${why}`),
    reset: () => clean.push("reset"),
  });
  assert.deepEqual(clean, ["call corten", "call gin"]);
});

test("a round that starts again in its count step goes on only where that step started in another boot, known by its ID", () => {
  const boot = "0f1e2d3c-4b5a-4968-8776-655443322110", other = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  const started = (/** @type {string} */ line) => `t boot\nt start fixture\nt end fixture\nt ${line}\n`;
  const why = (/** @type {string} */ what) => `the round stopped in its count step and ${what}, so a perf or probe that step started may still run; nothing more runs on this host`;
  // The same boot: run-all.mjs itself was killed or stopped, and the count's perf may still run.
  assert.equal(countRestartError(started(`start count ${boot}`), boot), why("it started again in the boot its count step started in"));
  // No boot ID on the start line (a round started before this change), or none to compare with now.
  assert.equal(countRestartError(started("start count"), boot), why("its count step's start recorded no boot ID"));
  assert.equal(countRestartError(started("start count not-a-boot-id"), boot), why("its count step's start recorded no boot ID"));
  assert.equal(countRestartError(started(`start count ${boot}`), null), why("this boot's ID cannot be read"));
  // The controls: a count step that started in another boot, one that ended, and a restart in another step.
  assert.equal(countRestartError(started(`start count ${other}`), boot), null);
  assert.equal(countRestartError(started(`start count ${boot}`) + "t end count\nt start conform\n", boot), null);
  assert.equal(countRestartError(started("start conform"), boot), null);
  assert.equal(countRestartError("", boot), null);
  // resumeAt reads the start line with its boot ID as before.
  assert.deepEqual(resumeAt(started(`start count ${other}`), "fixture"), resumeAt(started("start count"), "fixture"));
  // A last line with no end was a write cut short, which may have been the count step's start, whole
  // or not: read as a count step that did not end, in this boot or another.
  const cut = "the round's progress file ends in a line cut short, so whether its count step started is not known and a perf or probe that step started may still run; nothing more runs on this host";
  for (const text of ["t boot\nt start fixture\nt end fixture\nt start co", "t boot\nt start fixture\nt end fixture\nt sta", "t boot\nt start fixture\nt end fixture\nt", `t boot\nt start count ${other}`, "t boot\nt start conform\nt end conf"]) {
    assert.equal(countRestartError(text, boot), cut, JSON.stringify(text));
  }
});

test("a relaunch checks every progress journal on the droplet before anything clears it", () => {
  const boot = "0f1e2d3c-4b5a-4968-8776-655443322110", other = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  const envelope = (/** @type {string[]} */ rows, id = boot) => [id, "progress-v1", ...rows, "end progress", ""].join("\n");
  const answer = (/** @type {string | null} */ text, id = boot) => envelope(text === null ? [] : [`results-r1.progress ${Buffer.from(text).toString("base64")}`], id);
  const unfinished = `t boot\nt start fixture\nt end fixture\nt start count ${boot}\n`;
  // A count step that started in this boot and did not end, whether or not the round recorded its
  // failure after a count halt, a cut last line, or no boot ID to compare: refused.
  assert.match(relaunchError(answer(unfinished)) ?? "", /stopped in its count step and it started again in the boot its count step started in/);
  assert.match(relaunchError(answer(`${unfinished}t failed\n`)) ?? "", /it started again in the boot its count step started in/);
  assert.match(relaunchError(answer("t boot\nt start fixture\nt end fixture\nt start co")) ?? "", /ends in a line cut short/);
  assert.match(relaunchError(answer(unfinished, "")) ?? "", /boot ID and progress journals could not be read/);
  assert.match(relaunchError(answer(unfinished).replaceAll("\n", "\r\n")) ?? "", /it started again in the boot/);
  // The controls: a count step that started in another boot or ended, an empty file and none.
  assert.equal(relaunchError(answer(unfinished, other)), null);
  assert.equal(relaunchError(answer(`${unfinished}t end count\nt start conform\n`)), null);
  assert.equal(relaunchError(answer("")), null);
  assert.equal(relaunchError(answer(null)), null);
  // An answer that is not relaunchCustody's leaves the file's content unknown: refused.
  const good = Buffer.from(unfinished).toString("base64"), row = `results-r1.progress ${good}`;
  assert.match(relaunchError(envelope(["results-r1.progress ", `results-r2.progress ${good}`])) ?? "", /results-r2\.progress:/);
  for (const bad of ["", boot, `${boot}\n`, envelope(["something"]), envelope(["results-r1.progress !!!"]), envelope([`${row}x`]), envelope([row, row]), envelope([row, "results-r0.progress "]), envelope([row]).replace("end progress\n", ""), envelope(["results-r1.progress /w=="])]) {
    assert.match(relaunchError(bad) ?? "", /could not be read/, JSON.stringify(bad));
  }
});

// systemctl as relaunchCustody, startUnit and droplet.mjs call it, answering from FAKE_* variables
// (a known, disabled, inactive unit with no control group of its own, whose start succeeds and
// which is then active, unless they say otherwise; FAKE_RELOAD_HOOK, when set, runs at
// daemon-reload; with FAKE_STARTED, a start makes that file, and while it exists the unit reads
// FAKE_STARTED_STATE, active unless set, as another run of it (InvocationID and state change time);
// with FAKE_START_DONE, a start appends "all done" to that file, as a round that finished at once
// would; a job is queued for it, its id the first word of the file FAKE_JOBS names, while that file
// exists; a snapshot (show with several -p, unitSnapshot) leaves out its Job line with
// FAKE_JOBS_FAIL; with FAKE_FLIP, a file counting the state reads, the unit reads as started (a
// start that completed meanwhile) from read FAKE_FLIP_AT on, the second unless set); while the file
// FAKE_START_IN_DOWNLOAD names exists (the droplet's ssh stand-in makes it at a download), the unit
// reads as another run of it, active; each call recorded in FAKE_SYSTEMCTL_LOG.
const fakeSystemctl = [
  "#!/bin/sh",
  'printf "%s\\n" "$*" >> "$FAKE_SYSTEMCTL_LOG"',
  'started=; if [ -n "$FAKE_STARTED" ] && [ -e "$FAKE_STARTED" ]; then started=1; fi',
  'if [ -n "$FAKE_START_IN_DOWNLOAD" ] && [ -e "$FAKE_START_IN_DOWNLOAD" ]; then started=1; FAKE_STARTED_STATE=active; fi',
  'flip() { [ -n "$FAKE_FLIP" ] || return 0; n=$(($(cat "$FAKE_FLIP" 2>/dev/null || echo 0) + 1)); echo "$n" > "$FAKE_FLIP"; [ "$n" -lt "${FAKE_FLIP_AT:-2}" ] || { started=1; FAKE_STARTED_STATE=active; }; }',
  'state() { if [ -n "$started" ]; then echo "${FAKE_STARTED_STATE-active}"; else echo "${FAKE_STATE-inactive}"; fi; }',
  'case "$1" in',
  "  show)",
  '    if [ "$4" = "-p" ]; then',
  '      [ -z "$FAKE_STATE_FAIL" ] || exit 1',
  "      flip",
  '      s=$(state); job=; if [ -n "$FAKE_JOBS" ] && [ -e "$FAKE_JOBS" ]; then read -r job rest < "$FAKE_JOBS"; fi',
  '      echo "ActiveState=$s"; case "$s" in active) echo "SubState=running" ;; *) echo "SubState=dead" ;; esac',
  '      [ -n "$FAKE_JOBS_FAIL" ] || echo "Job=$job"',
  '      if [ -n "$started" ]; then echo "InvocationID=bbbb"; echo "StateChangeTimestampMonotonic=2000"; else echo "InvocationID=aaaa"; echo "StateChangeTimestampMonotonic=1000"; fi',
  "      exit 0",
  "    fi",
  '    case "$3" in',
  '      LoadState) [ -z "$FAKE_LOAD_FAIL" ] || exit 1; if [ -n "$FAKE_RETIREMENT" ]; then if [ -e "$FAKE_REMOTE/systemd/$5" ] || [ -L "$FAKE_REMOTE/systemd/$5" ]; then echo loaded; else echo not-found; fi; else echo "${FAKE_LOAD-loaded}"; fi ;;',
  '      FragmentPath) if [ -e "$FAKE_REMOTE/systemd/$5" ] || [ -L "$FAKE_REMOTE/systemd/$5" ]; then echo "$FAKE_REMOTE/systemd/$5"; fi ;;',
  '      DropInPaths) printf "%s\\n" "$FAKE_DROP_INS" ;;',
  '      NeedDaemonReload) echo "${FAKE_NEEDS_RELOAD-no}" ;;',
  '      ActiveState) [ -z "$FAKE_STATE_FAIL" ] || exit 1; flip; state ;;',
  '      ControlGroup) [ -z "$FAKE_CG_FAIL" ] || exit 1; echo "${FAKE_CG-}" ;;',
  "    esac ;;",
  '  disable) exit "${FAKE_DISABLE_RC:-0}" ;;',
  '  stop) exit "${FAKE_STOP_RC:-0}" ;;',
  '  start) [ -z "$FAKE_STARTED" ] || : > "$FAKE_STARTED"; [ -z "$FAKE_START_DONE" ] || echo "all done" >> "$FAKE_START_DONE"; exit "${FAKE_START_RC:-0}" ;;',
  '  is-active) exit "${FAKE_ACTIVE_RC:-0}" ;;',
  '  list-jobs) [ -z "$FAKE_JOBS_FAIL" ] || exit 1; if [ -n "$FAKE_JOBS" ] && [ -e "$FAKE_JOBS" ]; then cat "$FAKE_JOBS"; fi ;;',
  '  list-units) [ -z "$FAKE_PEERS_FAIL" ] || exit 1; printf "%s\\n" "$FAKE_PEERS" ;;',
  '  list-unit-files) [ -z "$FAKE_INSTALLED_FAIL" ] || exit 1; printf "%s\\n" "$FAKE_INSTALLED" ;;',
  '  daemon-reload) [ -z "$FAKE_RELOAD_HOOK" ] || sh "$FAKE_RELOAD_HOOK" ;;',
  '  is-enabled) echo "${FAKE_ENABLED-disabled}"; [ "${FAKE_ENABLED-disabled}" = enabled ] ;;',
  "esac",
  "exit 0",
  "",
].join("\n");

test("a unit has ended only when two snapshots, each its state and job from one query, agree and read inactive or failed with no job", () => {
  const snap = (/** @type {string} */ state, job = "", invocation = "aaaa", changed = "1000") => `ActiveState=${state} InvocationID=${invocation} Job=${job} StateChangeTimestampMonotonic=${changed} SubState=${state === "active" ? "running" : "dead"}`;
  assert.ok(snapshotsEnded(snap("inactive"), snap("inactive")));
  assert.ok(snapshotsEnded(snap("failed"), `${snap("failed")}\n`));
  // A start that completed between them, a job queued, a state not ended, or another run of it.
  assert.ok(!snapshotsEnded(snap("inactive"), snap("active", "", "bbbb", "2000")));
  assert.ok(!snapshotsEnded(snap("inactive", "4242"), snap("inactive", "4242")));
  assert.ok(!snapshotsEnded(snap("active"), snap("active")));
  assert.ok(!snapshotsEnded(snap("inactive"), snap("inactive", "", "bbbb", "2000")));
  // One snapshot alone, or an answer that is not each property once, is not an answer.
  assert.ok(!snapshotsEnded(snap("inactive"), "unreadable"));
  assert.ok(!snapshotsEnded("ActiveState=inactive", "ActiveState=inactive"));
  const noJob = snap("inactive").replace(" Job=", " ");
  assert.ok(!snapshotsEnded(noJob, noJob));
  const twice = snap("inactive").replace("Job=", "ActiveState=inactive Job=");
  assert.ok(!snapshotsEnded(twice, twice));
  // The query names every property once, so systemd answers them from one reply.
  assert.match(unitSnapshot("corten-bench-r1"), /systemctl show -p ActiveState -p SubState -p Job -p InvocationID -p StateChangeTimestampMonotonic 'corten-bench-r1\.service'/);
});

test("a relaunch reads the round's progress file only once systemd confirms its unit is disabled, stopped and inactive with no process in its control group or below it", { skip: process.platform !== "linux" && "needs Linux's /proc" }, () => {
  const root = mkdtempSync(join(tmpdir(), "relaunch-custody-"));
  try {
    const bin = join(root, "bin");
    mkdirSync(bin);
    writeFileSync(join(bin, "systemctl"), fakeSystemctl, { mode: 0o755 });
    const units = join(root, "systemd");
    const cgroups = join(root, "cgroup");
    mkdirSync(units);
    mkdirSync(cgroups);
    writeFileSync(join(cgroups, "cgroup.controllers"), "cpu io memory pids\n");
    const group = join(cgroups, "system.slice", "corten-bench-r1.service");
    const progress = join(root, "results-r1.progress");
    const bootId = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
    const script = relaunchCustody("corten-bench-r1", progress, { unitDir: units, cgroupRoot: cgroups });
    const log = join(root, "log");
    /** @param {Record<string, string>} fake */
    const run = (fake = {}, body = script) => {
      rmSync(log, { force: true });
      const r = spawnSync("bash", ["-c", body], { encoding: "utf8", env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, FAKE_SYSTEMCTL_LOG: log, ...fake } });
      return { ...r, calls: existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : [] };
    };
    // A unit not confirmed stopped is refused (exit 4: the launch leaves the droplet); only a boot
    // A boot ID or progress journal that cannot be read refuses too.
    const refused = (/** @type {Record<string, string>} */ fake, /** @type {RegExp} */ why, /** @type {string} */ label, body = script, status = 4) => {
      const r = run(fake, body);
      assert.equal(r.status, status, `${label}: ${r.stdout}${r.stderr}`);
      assert.match(r.stderr, why, label);
      assert.equal(r.stdout, "", label);
      return r;
    };
    const ok = (/** @type {Record<string, string>} */ fake, /** @type {string} */ label, body = script) => {
      const r = run(fake, body);
      assert.equal(r.status, 0, `${label}: ${r.stderr}`);
      return r;
    };
    // A query or command that failed is not an answer: a disable or a stop that failed, a load
    // state, state or control group that could not be read, and no load state at all.
    refused({ FAKE_DISABLE_RC: "1" }, /unit corten-bench-r1: its disable failed/, "disable failed");
    refused({ FAKE_STOP_RC: "5" }, /unit corten-bench-r1: its stop failed/, "stop failed");
    refused({ FAKE_LOAD_FAIL: "1" }, /its load state could not be read/, "load state failed");
    refused({ FAKE_LOAD: "" }, /its load state could not be read/, "no load state");
    refused({ FAKE_STATE_FAIL: "1" }, /its state and job could not be read/, "state failed");
    refused({ FAKE_CG_FAIL: "1" }, /its control group could not be read/, "control group failed");
    // A snapshot without its Job (not each property once), or a job queued for the unit after
    // its stop.
    const jobs = join(root, "jobs");
    refused({ FAKE_JOBS_FAIL: "1" }, /unit corten-bench-r1: its state and job could not be read/, "snapshot without its job");
    writeFileSync(jobs, "4242 corten-bench-r1.service start waiting\n");
    refused({ FAKE_JOBS: jobs }, /a job for it is queued after its stop \(job 4242\), so it may yet start/, "job queued");
    rmSync(jobs);
    // A start that completes after the unit's state is read and before its job is (two queries
    // apart, the old check read inactive with nothing queued while the unit was active): the
    // unit's state and job come from one snapshot, and a second after the control group, the boot
    // and the progress file must be the same, so the start refuses, here and in the clear's check.
    const flips = join(root, "flips");
    for (const [label, body] of /** @type {const} */ ([["first check", script], ["clear's check", relaunchCustody("corten-bench-r1", progress, { unitDir: units, cgroupRoot: cgroups, observe: true })]])) {
      rmSync(flips, { force: true });
      refused({ FAKE_FLIP: flips }, /it changed while its custody was read \(from \S+=inactive .* to \S+=active .*\), so it may have started/, `start completed between reads, ${label}`, body);
    }
    rmSync(flips, { force: true });
    // A unit a boot could still start: still enabled, enablement unknown, or a wants link left
    // (a unit file without [Install] has nothing for disable to remove).
    refused({ FAKE_ENABLED: "enabled" }, /it is enabled after its disable, so a boot could start it/, "enabled");
    refused({ FAKE_ENABLED: "" }, /of unknown enablement/, "enablement unknown");
    mkdirSync(join(units, "multi-user.target.wants"));
    symlinkSync(join(units, "corten-bench-r1.service"), join(units, "multi-user.target.wants", "corten-bench-r1.service"));
    refused({}, /multi-user\.target\.wants\/corten-bench-r1\.service is left, so a boot could start it/, "wants link");
    rmSync(join(units, "multi-user.target.wants"), { recursive: true, force: true });
    // A stop that did not take.
    for (const state of ["active", "deactivating", "reloading"]) refused({ FAKE_STATE: state }, new RegExp(`it is ${state} after its stop`), state);
    refused({ FAKE_STATE: "" }, /it is of unknown state after its stop/, "no state");
    // A unit systemd no longer has a file for may still run: its state is read all the same.
    refused({ FAKE_LOAD: "not-found", FAKE_STATE: "active" }, /it is active after its stop/, "not-found, active");
    // Something left in a child of its control group: cgroup.procs lists only the group's own
    // processes, so the group's own file is empty; cgroup.events counts the whole subtree.
    mkdirSync(join(group, "escaped"), { recursive: true });
    writeFileSync(join(group, "cgroup.procs"), "");
    writeFileSync(join(group, "escaped", "cgroup.procs"), "4242\n");
    writeFileSync(join(group, "cgroup.events"), "populated 1\nfrozen 0\n");
    refused({}, /it still has processes after its stop/, "child group populated");
    refused({ FAKE_CG: "/system.slice/corten-bench-r1.service" }, /it still has processes after its stop/, "named group populated");
    writeFileSync(join(group, "cgroup.events"), "frozen 0\n");
    refused({}, /it still has processes after its stop/, "events without populated");
    rmSync(join(group, "cgroup.events"));
    refused({}, /its control group's events could not be read/, "events unreadable");
    refused({ FAKE_CG: "system.slice/corten-bench-r1.service" }, /is not a path/, "relative group");
    writeFileSync(join(group, "cgroup.events"), "populated 0\nfrozen 0\n");
    rmSync(join(cgroups, "cgroup.controllers"));
    refused({}, /no cgroup v2 hierarchy can be read/, "no cgroup v2");
    writeFileSync(join(cgroups, "cgroup.controllers"), "cpu io memory pids\n");
    // Confirmed: disabled, stopped, inactive, and its group empty to the bottom, or absent.
    const stopped = ok({}, "group empty");
    assert.deepEqual(stopped.calls.slice(0, 6), ["list-unit-files --type=service --no-legend --no-pager", "list-units --all --plain --no-legend --no-pager corten-bench-*.service", "show -p LoadState --value corten-bench-r1.service", "disable --quiet corten-bench-r1.service", "stop corten-bench-r1.service", "is-enabled corten-bench-r1.service"]);
    assert.equal(stopped.stdout, `${bootId}\nprogress-v1\nend progress\n`);
    assert.equal(relaunchError(stopped.stdout), null);
    // The requested r1 has no progress, but an interrupted count from r2 still owns this boot.
    const other = join(root, "results-r2.progress");
    writeFileSync(other, `t boot\nt start count ${bootId}\n`);
    assert.match(relaunchError(ok({}, "r2 interrupted in this boot").stdout) ?? "", /results-r2\.progress:.*started again in the boot/);
    writeFileSync(other, `t boot\nt start count ${bootId}\nt end count\n`);
    assert.equal(relaunchError(ok({}, "r2 count ended").stdout), null);
    writeFileSync(other, "t boot\nt start count aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee\n");
    assert.equal(relaunchError(ok({}, "r2 count began in an older boot").stdout), null);
    rmSync(other);
    ok({ FAKE_CG: "/system.slice/corten-bench-r1.service" }, "named group empty");
    // The clear's second check only reads: it disables and stops nothing, so a unit that started
    // again since the first check (active, enabled, or with processes) fails it, and one that did
    // not reads as the first check did.
    const observed = relaunchCustody("corten-bench-r1", progress, { unitDir: units, cgroupRoot: cgroups, observe: true });
    const stopsNothing = (/** @type {{ calls: string[] }} */ r, /** @type {string} */ label) => assert.ok(!r.calls.some((c) => /^(disable|stop) /.test(c)), `${label}: ${r.calls.join("; ")}`);
    for (const state of ["active", "activating", "reloading"]) stopsNothing(refused({ FAKE_STATE: state }, new RegExp(`it is ${state} since the launch's custody check`), `observe ${state}`, observed), state);
    stopsNothing(refused({ FAKE_ENABLED: "enabled" }, /it is enabled since the launch's custody check, so a boot could start it/, "observe enabled", observed), "observe enabled");
    writeFileSync(join(group, "cgroup.events"), "populated 1\nfrozen 0\n");
    stopsNothing(refused({}, /it still has processes since the launch's custody check/, "observe populated", observed), "observe populated");
    writeFileSync(join(group, "cgroup.events"), "populated 0\nfrozen 0\n");
    // A start queued for the disabled unit since the first check, its job waiting its turn: the
    // unit still reads inactive with an empty group, so only its job shows it. A queue that could
    // not be read refuses too. Neither stops anything.
    writeFileSync(jobs, "4243 corten-bench-r1.service start waiting\n");
    stopsNothing(refused({ FAKE_JOBS: jobs }, /a job for it is queued since the launch's custody check \(job 4243\), so it may yet start/, "observe job queued", observed), "observe job queued");
    rmSync(jobs);
    stopsNothing(refused({ FAKE_JOBS_FAIL: "1" }, /its state and job could not be read/, "observe snapshot without its job", observed), "observe snapshot without its job");
    const same = ok({}, "observe unchanged", observed);
    stopsNothing(same, "observe unchanged");
    assert.equal(same.stdout, stopped.stdout);
    const installedPeer = join(units, "corten-bench-r2.service");
    // An installed peer may be an older unit that does not take the gate, even if inactive
    // at this instant and its prior journal is complete. Do not try to stop or remove it.
    writeFileSync(installedPeer, "ExecStart=/bin/bash /bench/round-r2.sh\n");
    stopsNothing(refused({}, /different benchmark unit is installed/, "legacy peer before any stop"), "legacy peer before any stop");
    stopsNothing(refused({}, /different benchmark unit is installed/, "legacy peer", observed), "legacy peer");
    assert.ok(existsSync(installedPeer));
    rmSync(installedPeer);
    stopsNothing(refused({ FAKE_PEERS: "corten-bench-r2.service loaded active running Peer" }, /different benchmark unit is loaded/, "loaded peer", observed), "loaded peer");
    stopsNothing(refused({ FAKE_INSTALLED: "corten-bench-r2.service enabled enabled" }, /different benchmark unit is installed/, "unloaded installed peer"), "unloaded installed peer");
    stopsNothing(refused({ FAKE_INSTALLED_FAIL: "1" }, /other installed benchmark units could not be checked/, "installed inventory failed", observed), "installed inventory failed");
    ok({ FAKE_INSTALLED: "cron.service enabled enabled\ncorten-bench-r1.service enabled enabled" }, "other installed services are not standalone peers", observed);
    stopsNothing(refused({ FAKE_PEERS_FAIL: "1" }, /other loaded benchmark units could not be checked/, "peer inventory failed", observed), "peer inventory failed");
    ok({ FAKE_PEERS: "corten-bench-r1.service loaded inactive dead Round" }, "the target is the only loaded unit", observed);
    // A peer journal added after the first observation must fence the actual clear.
    const lock = join(root, "launch.lock"), sentinel = join(root, "keep");
    symlinkSync("ours", lock);
    writeFileSync(sentinel, "still here");
    writeFileSync(other, `t boot\nt start count ${bootId}\n`);
    stopsNothing(refused({}, /progress journal inventory changed/, "peer started since first check", clearAfterCustody({ lock, token: "ours", custody: observed, expected: stopped.stdout, clear: `rm ${quote(sentinel)}` })), "changed inventory");
    assert.equal(readFileSync(sentinel, "utf8"), "still here");
    rmSync(other);
    // Two snapshots, one query each, and no separate state or job-queue read.
    assert.equal(same.calls.filter((c) => c === "show -p ActiveState -p SubState -p Job -p InvocationID -p StateChangeTimestampMonotonic corten-bench-r1.service").length, 2, same.calls.join("; "));
    assert.ok(!same.calls.some((c) => c.startsWith("list-jobs") || c === "show -p ActiveState --value corten-bench-r1.service"), same.calls.join("; "));
    rmSync(join(cgroups, "system.slice"), { recursive: true, force: true });
    ok({}, "no group");
    for (const enabled of ["static", "masked"]) ok({ FAKE_ENABLED: enabled }, enabled);
    // A unit systemd confirms it does not have: nothing to disable or stop, and neither is called.
    const missing = ok({ FAKE_LOAD: "not-found", FAKE_DISABLE_RC: "1", FAKE_STOP_RC: "5", FAKE_ENABLED: "" }, "not-found");
    assert.ok(!missing.calls.some((c) => /^(disable|stop|is-enabled) /.test(c)), missing.calls.join("; "));
    // A failed unit is stopped too; its progress file comes back byte for byte.
    writeFileSync(progress, `t boot\nt start count ${bootId}\n`);
    assert.match(relaunchError(ok({ FAKE_STATE: "failed" }, "failed").stdout) ?? "", /it started again in the boot its count step started in/);
    writeFileSync(progress, "t boot\nt start co");
    assert.match(relaunchError(ok({}, "cut").stdout) ?? "", /ends in a line cut short/);
    writeFileSync(other, Buffer.alloc(32_768, 0x0a));
    refused({}, /the progress file inventory could not be read/, "progress inventory exceeds the shell argument budget");
    rmSync(other);
    // A progress file that cannot be read prints nothing.
    rmSync(progress);
    mkdirSync(progress);
    refused({}, /the progress file inventory could not be read/, "progress unreadable");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("an installed round cannot start after the last journal scan and before the checkout clear", { skip: process.platform !== "linux" && "needs Linux flock" }, () => {
  const root = mkdtempSync(join(tmpdir(), "round-clear-gate-"));
  try {
    const state = join(root, "state"), checkout = join(root, "checkout");
    mkdirSync(state);
    mkdirSync(checkout);
    const lock = launchLock(state), script = join(checkout, "peer.sh");
    const peer = join(checkout, "results-r2.progress"), started = join(root, "started");
    const attempted = join(root, "attempted");
    const ready = join(root, "ready"), notify = join(state, "notify");
    symlinkSync("ours", lock);
    copyFileSync(join(import.meta.dirname, "count-progress.mjs"), join(state, "count-progress.mjs"));
    writeFileSync(join(state, "start-round.sh"), launchGuard({ token: "ours", gate: state, progressDir: checkout, notify }));
    writeFileSync(notify, `#!/bin/sh\n[ "$1" = --ready ] && touch ${quote(ready)}\n`, { mode: 0o755 });
    const boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
    writeFileSync(script, `[ -f ${quote(ready)} ] || exit 99; printf 't start count %s\\n' ${quote(boot)} > ${quote(peer)}; touch ${quote(started)}\n`);
    const start = unit({ description: "peer round", script, log: join(root, "log"), atBoot: true, hours: 1, checkoutGate: state })
      .split("\n").find((line) => line.startsWith("ExecStart="))?.slice("ExecStart=".length);
    assert.ok(start);
    const custody = (/** @type {boolean} */ tryPeer) => [
      `snapshot=$(bash -c ${quote(countProgressSnapshot(checkout))}) || exit 1`,
      ...(tryPeer ? [`(${start}); printf '%s\\n' "$?" > ${quote(attempted)}`] : []),
      'printf "%s\\n" "$snapshot"',
    ].join("\n");
    const sh = (/** @type {string} */ command) => spawnSync("bash", ["-c", command], { encoding: "utf8", timeout: 5000 });
    // The saved snapshot must not be duplicated into the shell command when it is large.
    writeFileSync(join(checkout, "results-r3.progress"), "t end count\n".repeat(1_700));
    const first = sh(custody(false));
    assert.equal(first.status, 0, first.stderr);
    assert.equal(relaunchError(first.stdout), null);
    assert.ok(first.stdout.length > 27_000);
    const clear = (/** @type {string} */ clear, tryPeer = false) => sh(clearAfterCustody({ lock, token: "ours", custody: custody(tryPeer), expected: first.stdout, clear }));
    // Reverse ordering: a round that already owns the gate prevents even the final scan.
    const blocked = sh(`exec 8<${quote(state)}; flock -nx 8 || exit 99; bash -c ${quote(clearAfterCustody({ lock, token: "ours", custody: custody(true), expected: first.stdout, clear: "exit 99" }))}`);
    assert.equal(blocked.status, 4, blocked.stderr);
    assert.match(blocked.stderr, /the shared benchmark checkout is in use/);
    assert.ok(!existsSync(attempted));

    const legacy = join(state, "launch-r4.lock");
    symlinkSync("old-controller", legacy);
    assert.match(sh(start).stderr, /legacy launch reservation/);
    assert.ok(!existsSync(ready) && !existsSync(started));
    assert.match(clear("exit 99").stderr, /legacy launch reservation/);
    assert.ok(existsSync(checkout));
    assert.equal(readlinkSync(legacy), "old-controller");
    rmSync(legacy);

    // The same installed unit can run when the gate is free. A contention result must not be a
    // missing executable or an ordinary failure of the peer script.
    assert.equal(sh(start).status, 0);
    assert.ok(existsSync(started));
    rmSync(started);
    rmSync(ready);
    const stopped = sh(start);
    assert.equal(stopped.status, 4, stopped.stderr);
    assert.match(stopped.stderr, /results-r2\.progress:.*started again in the boot/);
    assert.ok(!existsSync(ready) && !existsSync(started), "a resumed checkout must not bypass the installed journal check");
    assert.equal(readFileSync(peer, "utf8"), `t start count ${boot}\n`);
    rmSync(peer);
    rmSync(lock);
    symlinkSync("another-controller", lock);
    assert.match(sh(start).stderr, /another launch owns the checkout/);
    assert.ok(!existsSync(ready) && !existsSync(started));
    rmSync(lock);
    // Boot resumes get the same check without a live launcher. An earlier boot's count
    // cannot still be running, so a complete record naming that boot is allowed.
    const earlier = boot === "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee" ? "bbbbbbbb-bbbb-4ccc-8ddd-eeeeeeeeeeee" : "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    writeFileSync(peer, `t start count ${earlier}\n`);
    assert.equal(sh(start).status, 0);
    assert.ok(existsSync(ready) && existsSync(started));
    rmSync(peer);
    rmSync(started);
    rmSync(ready);
    symlinkSync("ours", lock);
    const result = clear(`rm -rf -- ${quote(checkout)}`, true);
    assert.equal(result.status, 0, result.stderr);
    assert.ok(!existsSync(checkout));
    assert.ok(!existsSync(started), "the peer started and its newly written journal was lost at clear");
    assert.equal(readFileSync(attempted, "utf8"), "4\n");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("journal inventory distinguishes a genuinely missing directory from a hidden descendant", { skip: process.platform !== "linux" && "needs Linux's /proc and permissions" }, () => {
  const root = mkdtempSync(join(tmpdir(), "round-hidden-journal-"));
  const restricted = join(root, "restricted");
  try {
    chmodSync(root, 0o755);
    mkdirSync(restricted);
    const actual = join(restricted, "bench", "fullstack");
    mkdirSync(actual, { recursive: true });
    writeFileSync(join(actual, "results-r2.progress"), "t start count\n");
    const asReader = process.getuid?.() === 0 ? { uid: 65534, gid: 65534 } : {};
    const snapshot = (/** @type {string} */ dir) => spawnSync("bash", ["-c", countProgressSnapshot(dir)], { ...asReader, encoding: "utf8", timeout: 5000 });
    assert.match(snapshot(actual).stdout, /results-r2\.progress /);
    const missing = snapshot(join(root, "missing", "fullstack"));
    assert.equal(missing.status, 0, missing.stderr);
    assert.match(missing.stdout, /progress-v1\nend progress\n$/);
    chmodSync(restricted, 0o644);
    const hidden = snapshot(actual);
    assert.equal(hidden.status, 1, "an unsearchable path is not proof of an empty inventory");
    assert.equal(hidden.stdout, "");
  } finally {
    if (existsSync(restricted)) chmodSync(restricted, 0o755);
    rmSync(root, { recursive: true, force: true });
  }
});

test("the final clear of a large admitted journal inventory fits a Windows SSH argument", () => {
  const boot = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  const progress = Buffer.from("t end count\n".repeat(1_700)).toString("base64");
  const expected = `${boot}\nprogress-v1\nresults-r1.progress ${progress}\nend progress\n`;
  assert.equal(relaunchError(expected), null);
  assert.ok(expected.length > 27_000);
  const clear = clearAfterCustody({ lock: launchLock(), token: "ours", custody: "cat /tmp/snapshot", expected, clear: ":" });
  assert.ok(clear.length < 8_192, `the final clear script embeds ${clear.length} characters`);
});

test("a launch's lock is taken by one launch at a time, and the clear runs only under it, after a custody check that reads as the first did", { skip: process.platform === "win32" && "needs ln -s and readlink" }, () => {
  const root = mkdtempSync(join(tmpdir(), "launch-lock-"));
  try {
    const lock = join(root, "var", "launch.lock");
    const sh = (/** @type {string} */ script) => spawnSync("bash", ["-c", script], { encoding: "utf8" });
    const target = () => { try { return readlinkSync(lock); } catch { return null; } };
    assert.equal(launchLock(), "/var/lib/corten-bench/launch.lock");
    // The first launch takes it, and takes it again (a step tried again); a second refuses, with
    // how to clear one a stopped launch left, and leaves it.
    assert.equal(sh(takeLaunch(lock, "launch-a")).status, 0);
    assert.equal(target(), "launch-a");
    assert.equal(sh(takeLaunch(lock, "launch-a")).status, 0);
    const second = sh(takeLaunch(lock, "launch-b"));
    assert.equal(second.status, 3);
    assert.match(second.stderr, /is held \(launch-a\): another droplet\.mjs is launching on this host/);
    assert.ok(second.stderr.includes(`rm ${lock}`), second.stderr);
    assert.equal(target(), "launch-a");
    assert.equal(sh(ownsLaunch(lock, "launch-a")).status, 0);
    const notOwned = sh(ownsLaunch(lock, "launch-b"));
    assert.equal(notOwned.status, 4);
    assert.match(notOwned.stderr, /this launch no longer holds/);
    // The clear: its custody check stands in as a file read twice; `clear` removes a sentinel.
    const state = join(root, "state");
    const sentinel = join(root, "sentinel");
    writeFileSync(state, "boot\nabsent\n");
    const step = (/** @type {string} */ token, clear = `rm ${quote(sentinel)}`) => sh(clearAfterCustody({ lock, token, custody: `cat ${quote(state)}`, expected: "boot\nabsent\n", clear }));
    writeFileSync(sentinel, "");
    // Another launch's token, or a custody that changed in between: nothing is cleared.
    const otherToken = step("launch-b");
    assert.equal(otherToken.status, 4);
    assert.match(otherToken.stderr, /no longer holds/);
    assert.ok(existsSync(sentinel));
    writeFileSync(state, "boot\npresent dCBzdGFydCBjb3VudAo=\n");
    const changed = step("launch-a");
    assert.equal(changed.status, 4);
    assert.match(changed.stderr, /changed between the launch's custody check and its clear, so nothing is cleared/);
    assert.ok(existsSync(sentinel));
    writeFileSync(state, "boot\nabsent\n");
    // A second check that fails (the unit started again since the first, which that check only
    // reads) refuses as a change does, and clears nothing.
    const startedAgain = sh(clearAfterCustody({ lock, token: "launch-a", custody: "echo 'unit corten-bench-r1: it is active since the first check' >&2; exit 1", expected: "boot\nabsent\n", clear: `rm ${quote(sentinel)}` }));
    assert.equal(startedAgain.status, 4, startedAgain.stderr);
    assert.match(startedAgain.stderr, /it is active since the first check/);
    assert.match(startedAgain.stderr, /could not be confirmed stopped and disabled, as the launch's custody check read it, at its clear \(above\), so nothing is cleared/);
    assert.ok(existsSync(sentinel));
    assert.ok(!existsSync(`${lock}.cleared`));
    // A clear that failed leaves no marker, so a step tried again checks again.
    assert.equal(step("launch-a", "false").status, 1);
    assert.ok(!existsSync(`${lock}.cleared`));
    // The same reading: cleared once; a step tried again after that does not clear again.
    assert.equal(step("launch-a").status, 0);
    assert.ok(!existsSync(sentinel));
    writeFileSync(sentinel, "");
    writeFileSync(state, "boot\npresent bm90IHRoZSBzYW1lCg==\n");
    assert.equal(step("launch-a").status, 0);
    assert.ok(existsSync(sentinel));
    // Released only by its holder.
    assert.equal(sh(releaseLaunch(lock, "launch-b")).status, 0);
    assert.equal(target(), "launch-a");
    assert.equal(sh(releaseLaunch(lock, "launch-a")).status, 0);
    assert.equal(target(), null);
    assert.ok(!existsSync(`${lock}.cleared`));
    assert.equal(sh(takeLaunch(lock, "launch-b")).status, 0);
    // A directory at the lock's path: `ln -s` alone would put the link inside it and go on.
    // Refused, with nothing made inside it, and so is a plain file there.
    assert.equal(sh(releaseLaunch(lock, "launch-b")).status, 0);
    mkdirSync(lock);
    const dir = sh(takeLaunch(lock, "launch-a"));
    assert.equal(dir.status, 3, dir.stderr);
    assert.match(dir.stderr, /is held \(not a link: something else is at its path\)/);
    assert.deepEqual(readdirSync(lock), []);
    assert.equal(sh(ownsLaunch(lock, "launch-a")).status, 4);
    rmdirSync(lock);
    writeFileSync(lock, "launch-a");
    assert.equal(sh(takeLaunch(lock, "launch-a")).status, 3);
    rmSync(lock);
    assert.equal(sh(takeLaunch(lock, "launch-a")).status, 0);
    assert.equal(target(), "launch-a");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("startUnit says its start settled only when systemctl start succeeded, and asks the manager nothing more after one that did not", { skip: process.platform === "win32" && "stands in for systemctl with a shell script" }, () => {
  const root = mkdtempSync(join(tmpdir(), "start-unit-"));
  try {
    const bin = join(root, "bin");
    mkdirSync(bin);
    writeFileSync(join(bin, "systemctl"), fakeSystemctl, { mode: 0o755 });
    const lock = join(root, "launch.lock");
    symlinkSync("launch-a", lock);
    const log = join(root, "systemctl.log");
    const run = (/** @type {Record<string, string>} */ fake, token = "launch-a") => {
      rmSync(log, { force: true });
      const r = spawnSync("bash", ["-c", startUnit(lock, token, "corten-bench-r1")], { encoding: "utf8", env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, FAKE_SYSTEMCTL_LOG: log, ...fake } });
      return { ...r, settled: startSettled(r.stdout), calls: existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : [] };
    };
    // A start that succeeded has settled; the manager is asked only whether the unit is active.
    const ok = run({});
    assert.equal(ok.status, 0, ok.stderr);
    assert.equal(ok.stdout, "start settled 0\n");
    assert.ok(ok.settled);
    assert.deepEqual(ok.calls, ["start corten-bench-r1", "is-active --quiet corten-bench-r1"]);
    // A start that succeeded whose unit is then not active (it already ended, or the check failed)
    // has settled all the same, and fails.
    const inactive = run({ FAKE_ACTIVE_RC: "3" });
    assert.equal(inactive.status, 1, inactive.stderr);
    assert.equal(inactive.stdout, "start settled 0\n");
    assert.ok(inactive.settled);
    assert.deepEqual(inactive.calls, ["start corten-bench-r1", "is-active --quiet corten-bench-r1"]);
    // Any other return may only have lost its reply from systemd while its job goes on, whatever
    // the manager would say afterwards: nothing settled is printed, and nothing more is asked.
    for (const [label, fake] of /** @type {[string, Record<string, string>][]} */ ([
      ["failed, the unit failed", { FAKE_START_RC: "1", FAKE_STATE: "failed" }],
      ["failed, the unit inactive", { FAKE_START_RC: "1", FAKE_STATE: "inactive" }],
      ["failed, the unit active", { FAKE_START_RC: "1", FAKE_STATE: "active" }],
      ["unit not found", { FAKE_START_RC: "5" }],
      ["the job failed", { FAKE_START_RC: "3" }],
    ])) {
      const r = run(fake);
      assert.equal(r.status, 1, label);
      assert.equal(r.stdout, "", label);
      assert.ok(!r.settled, label);
      assert.deepEqual(r.calls, ["start corten-bench-r1"], label);
    }
    // Only the line for a start that succeeded says it settled.
    for (const out of ["start settled 1\n", "start settled\n", "start settled 0 later\n", ""]) assert.ok(!startSettled(out), out);
    assert.ok(startSettled("start settled 0\r\n"));
    // A launch that no longer holds the lock starts nothing.
    const lost = run({}, "launch-b");
    assert.equal(lost.status, 4, lost.stderr);
    assert.deepEqual(lost.calls, []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("droplet.mjs uploads none of a round's progress files or logs from the working tree", () => {
  for (const member of ["./bench/fullstack/results-r1.progress", "bench/fullstack/results-m3.log", "./bench/live/results-l2.log", "./bench/live/results-l2.progress\r"]) assert.ok(hostOnlyFile(member), member);
  for (const member of ["./bench/fullstack/round.mjs", "./bench/fullstack/results-r1.progress.bak", "./bench/browser/results-r1.log", "./bench/fullstack/results/r1/run.log", "./x/bench/fullstack/results-r1.progress"]) assert.ok(!hostOnlyFile(member), member);
});

test("local round files do not mark the uploaded source tree dirty", (t) => {
  const scratch = mkdtempSync(join(tmpdir(), "round-local-status-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const root = join(scratch, "tree");
  const env = fixtureGitEnv({ GIT_CONFIG_GLOBAL: join(scratch, "global-config"), GIT_CONFIG_NOSYSTEM: "1", TAR_OPTIONS: "" });
  const run = (/** @type {string} */ program, /** @type {string[]} */ ...args) => {
    const result = spawnSync(program, args, {
      cwd: root, env, encoding: "utf8", timeout: 10_000,
    });
    assert.equal(result.status, 0, result.error?.message ?? result.stderr);
    return result.stdout.trim();
  };
  const git = (/** @type {string[]} */ ...args) => run("git", ...args);
  const source = "bench/fullstack/source.mjs";
  for (const suite of ["fullstack", "live"]) {
    const dir = join(root, "bench", suite);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "source.mjs"), "// source\n");
  }
  git("init", "-q");
  git("config", "core.ignoreCase", "true");
  git("config", "status.showUntrackedFiles", "no");
  git("add", ".");
  git("-c", "user.name=Round fixture", "-c", "user.email=round@example.invalid",
    "-c", "commit.gpgsign=false", "commit", "-qm", "source inputs");
  const inputs = { ...env, GIT_ICASE_PATHSPECS: "1" };
  const roundFiles = ["bench/fullstack/results-r1.progress", "bench/fullstack/results-.log",
    "bench/fullstack/results-nested/output.log", "bench/fullstack/results-r1.log/other.txt",
    "bench/live/results-l1.log", "bench/live/results-l1.progress"];
  const otherFiles = ["bench/fullstack/results-r1.progress.bak", "bench/fullstack/results-r2.LOG",
    "bench/live/Results-r3.progress", "bench/fullstack/fixtures/results-r1.log", "bench/live/source fixture.log"];
  const put = (/** @type {string} */ path) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), "local output\n");
  };
  for (const path of roundFiles) put(path);
  assert.equal(uploadedSourceDirty(root, inputs), false);
  assert.equal(uploadedSourceDirty(root, { ...inputs, TAR_OPTIONS: "--no-wildcards" }), true);
  for (const path of otherFiles) {
    put(path);
    assert.equal(uploadedSourceDirty(root, inputs), true, path);
    rmSync(join(root, path));
  }
  for (const path of otherFiles) put(path);
  const archive = "../upload.tar";
  run("tar", "-cf", archive, ...roundOutputTarArgs, "--exclude=./.git", ".");
  const members = run("tar", "-tf", archive).split(/\r?\n/).map(path => path.replace(/^\.\//, ""));
  for (const path of roundFiles) assert.ok(!members.includes(path), path);
  for (const path of otherFiles) assert.ok(members.includes(path), path);
  for (const path of otherFiles) rmSync(join(root, path));
  writeFileSync(join(root, source), "// changed source\n");
  assert.equal(uploadedSourceDirty(root, inputs), true);
  writeFileSync(join(root, source), "// source\n");
  const staged = "bench/fullstack/results-staged.log";
  const renamed = "bench/fullstack/results-staged.LOG";
  put(staged);
  git("add", "--", staged);
  renameSync(join(root, staged), join(scratch, "rename"));
  renameSync(join(scratch, "rename"), join(root, renamed));
  assert.equal(uploadedSourceDirty(root, inputs), true, "a staged round file renamed on disk still counts");
});

test("droplet.mjs on a reused droplet holds the round's launch from its custody check through its unit's start, clears what that round left only under it, and uploads no progress file", { skip: process.platform === "win32" && "stands in for ssh with a shell script" }, async (t) => {
  const root = mkdtempSync(join(tmpdir(), "relaunch-droplet-"));
  try {
    // droplet.mjs and what it imports, in a tree of their own with a fixture, so the launch
    // uploads (with the real tar) only that tree. The tree has a local progress file saying
    // the round finished and a log saying it is all done, as a local round would leave.
    const tree = join(root, "tree");
    const fullstack = join(tree, "bench", "fullstack");
    mkdirSync(join(fullstack, "fixtures"), { recursive: true });
    mkdirSync(join(tree, "bench", "live"));
    for (const file of ["droplet.mjs", "apps.mjs", "conformance.mjs", "inventory.mjs", "pack.mjs", "passes.mjs", "round.mjs", "count-perf.mjs", "count-admission.mjs", "count-progress.mjs"]) copyFileSync(join(import.meta.dirname, file), join(fullstack, file));
    writeFileSync(join(fullstack, "trend.mjs"), `import { writeFileSync } from "node:fs";
if (process.env.FAKE_PROGRESS_AFTER_PUBLISH) writeFileSync(process.env.FAKE_PROGRESS_AFTER_PUBLISH, "t finished " + "0".repeat(32) + "\\n");`);
    copyFileSync(join(import.meta.dirname, "..", "live", "apps.mjs"), join(tree, "bench", "live", "apps.mjs"));
    writeFileSync(join(fullstack, "fixtures", "items.json"), JSON.stringify({ item_1: { id: "item_1" } }));
    writeFileSync(join(fullstack, "results-r1.progress"), "t boot\nt finished\n");
    writeFileSync(join(fullstack, "results-r1.log"), "all done\n");
    // The droplet is a directory: ssh runs each script there with its paths moved into it (but
    // provisioning, which it only records), scp copies into it, and systemctl, docker, npm and
    // npx are stand-ins; doctl fails (a reused droplet needs none). FAKE_HOOK, when it exists,
    // runs just before the clear, as another launch or operator would act between the two.
    const remote = join(root, "remote");
    const bin = join(root, "bin");
    mkdirSync(bin);
    writeFileSync(join(bin, "ssh"), [
      "#!/bin/sh",
      "for last; do :; done",
      'printf "ssh %s\\n=====\\n" "$last" >> "$FAKE_LOG"',
      'case "$last" in *cloud-init*) exit 0 ;; esac',
      // The clear's step, by words of it its quoting leaves whole.
      'case "$last" in *"so nothing is cleared"*) if [ -f "$FAKE_HOOK" ]; then sh "$FAKE_HOOK"; fi ;; esac',
      // /bench only where a path starts (not the second of /bench/bench). FAKE_FLOCK_WAIT, when
      // set, is how many seconds a step waits for its turn at the droplet's flock.
      'wait="s#^##"; [ -z "$FAKE_FLOCK_WAIT" ] || wait="s#-w [0-9][0-9]* /tmp/droplet.lock#-w $FAKE_FLOCK_WAIT /tmp/droplet.lock#"',
      'script=$(printf "%s" "$last" | sed -E -e "$wait" -e "s#(^|[^A-Za-z0-9_./-])/bench#\\1$FAKE_REMOTE/bench#g" -e "s#/var/lib/corten-bench#$FAKE_REMOTE/lock#g" -e "s#/sys/fs/cgroup#$FAKE_REMOTE/cgroup#g" -e "s#/etc/systemd/system#$FAKE_REMOTE/systemd#g" -e "s#/tmp/droplet.lock#$FAKE_REMOTE/droplet.lock#g" -e "s#/tmp/results.tgz#$FAKE_REMOTE/results.tgz#g")',
      // FAKE_DROP_START: the unit's start runs there, and then the connection drops before its
      // output comes back, as ssh reports a connection lost.
      'case "$last" in *"systemctl start corten-bench-r1"*|*"start settled"*) if [ -n "$FAKE_DROP_START" ]; then bash -c "$script" >/dev/null 2>&1; echo "Connection to 203.0.113.9 closed by remote host." >&2; exit 255; fi ;; esac',
      // FAKE_DROP_WATCH: the watch's look at the round (its script reads /proc/uptime) gets no
      // answer, as from a droplet that stopped answering; other calls go through.
      'case "$last" in */proc/uptime*) if [ -n "$FAKE_DROP_WATCH" ]; then if [ -n "$FAKE_PEER_WATCH" ]; then ln -s "$FAKE_PEER_WATCH" "$FAKE_REMOTE/lock/launch.lock" 2>/dev/null || :; fi; echo "ssh: connect to host 203.0.113.9 port 22: Connection timed out" >&2; exit 255; fi ;; esac',
      'script=$(printf "%s" "$script" | sed "s#/proc/uptime#$FAKE_REMOTE/uptime#g")',
      'if [ -f "$FAKE_REMOTE/progress-read-error" ]; then script="$(printf "%s\\n%s" \'tail() { command tail "$@"; return 1; }; export -f tail\' "$script")"; fi',
      'if [ -f "$FAKE_REMOTE/progress-lookup-error" ]; then script="$(printf "%s\\n%s" \'find() { if [ "$1" = -H ]; then return 1; fi; command find "$@"; }; export -f find\' "$script")"; fi',
      // FAKE_START_IN_DOWNLOAD: a download's archive step makes that file, as a start of the unit
      // that ran while the results were packed (the systemctl stand-in then reads it active).
      'case "$last" in *"tar -czf /tmp/results.tgz"*) if [ -n "$FAKE_START_IN_DOWNLOAD" ]; then : > "$FAKE_START_IN_DOWNLOAD"; fi ;; esac',
      'case "$last" in *"tar -czf /tmp/results.tgz"*) if [ -n "$FAKE_ARCHIVE_CD_FAIL" ]; then cd "$FAKE_REMOTE" || exit 1; if [ -d bench/bench/live ]; then mv bench/bench/live bench/bench/moved-live || exit 1; fi; fi ;; esac',
      'case "$last" in *"unproved() { exit 79; }"*) export FAKE_RETIREMENT=1 ;; esac',
      // FAKE_DROP: a step whose script holds that text runs there, and then every reply is lost.
      'if [ -n "$FAKE_DROP" ]; then case "$last" in *"$FAKE_DROP"*) bash -c "$script" >/dev/null 2>&1; echo "Connection to 203.0.113.9 closed by remote host." >&2; exit 255 ;; esac; fi',
      'p="$FAKE_REMOTE/bench/bench/fullstack/results-r1.progress"; if [ -n "$FAKE_RESTORE_FINISH" ] && grep -qx "t finished $FAKE_PROGRESS_AFTER_COPY" "$p"; then case "$last" in *"tail -n 1 -- "*) bash -c "$script"; rc=$?; printf "t finished %s\\n" "$FAKE_RESTORE_FINISH" > "$p"; exit "$rc" ;; esac; fi',
      'exec bash -c "$script"',
      "",
    ].join("\n"), { mode: 0o755 });
    // A download's archive comes from the droplet's directory (/tmp/results.tgz is moved into it).
    writeFileSync(join(bin, "scp"), [
      "#!/bin/sh",
      'printf "scp %s\\n=====\\n" "$*" >> "$FAKE_LOG"',
      "for last; do :; done",
      'eval "src=\\${$(($# - 1))}"',
      'case "$src" in',
      '  *:/tmp/results.tgz) if [ -n "$FAKE_BAD_SECOND_ARCHIVE" ] && [ -e "$FAKE_REMOTE/first-copy" ]; then',
      '       tar -czf "$last" --files-from /dev/null || exit 1',
      '     else cp "$FAKE_REMOTE/results.tgz" "$last" || exit 1; touch "$FAKE_REMOTE/first-copy"; fi ;;',
      '  *) if [ -n "$FAKE_UPLOAD_HOOK" ]; then sh "$FAKE_UPLOAD_HOOK" || exit 1; fi',
      '     if [ -n "$FAKE_UPLOAD_INTERRUPT" ]; then kill -s INT "$PPID"; exit 23; fi',
      '     [ -z "$FAKE_UPLOAD_FAIL" ] || exit 23',
      '     cp "$src" "$FAKE_REMOTE$(printf "%s" "${last#*:}")" || exit 1 ;;',
      'esac',
      'if [ -n "$FAKE_PROGRESS_AFTER_COPY" ]; then printf "t finished %s\\n" "$FAKE_PROGRESS_AFTER_COPY" > "$FAKE_REMOTE/bench/bench/fullstack/results-r1.progress"; fi',
      'if [ -n "$FAKE_COPY_HOOK" ]; then sh "$FAKE_COPY_HOOK" || exit 1; fi',
      'if [ -d "$FAKE_READY_RESULT" ]; then mkdir -p "$(dirname "$FAKE_RESULT")" && mv "$FAKE_READY_RESULT" "$FAKE_RESULT" || exit 1; fi',
      "",
    ].join("\n"), { mode: 0o755 });
    // doctl fails unless FAKE_DOCTL_CREATE or FAKE_DOCTL_LIST is set: then it lists no droplet (or
    // FAKE_DOCTL_LIST's line, for a --collect to find), creates one at the droplet's address, and
    // deletes it when asked. With FAKE_DOCTL_ACCOUNT, DigitalOcean answers (account get) and a
    // power cycle succeeds, so a droplet that does not answer is taken as stuck.
    writeFileSync(join(bin, "doctl"), [
      "#!/bin/sh",
      'printf "doctl %s\\n=====\\n" "$*" >> "$FAKE_LOG"',
      '[ -n "$FAKE_DOCTL_CREATE$FAKE_DOCTL_LIST" ] || exit 1',
      'case "$*" in "compute droplet delete"*) if [ -n "$FAKE_CHANGE_ON_DELETE" ]; then printf "t finished %s\\n" "$FAKE_CHANGE_ON_DELETE" > "$FAKE_REMOTE/bench/bench/fullstack/results-r1.progress"; exit 1; fi ;; esac',
      'case "$*" in "compute droplet delete"*) if [ -f "$FAKE_DELETE_HOOK" ]; then sh "$FAKE_DELETE_HOOK"; rm -- "$FAKE_DELETE_HOOK"; exit 1; fi ;; esac',
      'case "$*" in "compute droplet delete"*) if [ -n "$FAKE_DELETE_OWNER" ]; then readlink "$FAKE_REMOTE/lock/launch.lock" > "$FAKE_DELETE_OWNER"; fi ;; esac',
      'case "$*" in "compute droplet delete"*) if [ -n "$FAKE_DELETE_ALWAYS_FAIL" ]; then exit 1; fi ;; esac',
      'case "$*" in "account get"*|"compute droplet-action power-cycle"*) [ -n "$FAKE_DOCTL_ACCOUNT" ] && exit 0 ;; esac',
      'case "$*" in',
      '  "compute droplet list"*"--format ID --no-header") case "$FAKE_CREATE_CENSUS" in',
      '    multiple) printf "4242\\n4243\\n" ;; unreadable) exit 1 ;; *) : ;; esac ;;',
      '  "compute droplet list"*) [ -z "$FAKE_DOCTL_LIST" ] || echo "$FAKE_DOCTL_LIST" ;;',
      '  "compute droplet create"*) [ -z "$FAKE_CREATE_CENSUS" ] || exit 1; echo "4242 203.0.113.9" ;;',
      '  "compute droplet delete"*|"compute tag delete"*) exit 0 ;;',
      "  *) exit 1 ;;",
      "esac",
      "",
    ].join("\n"), { mode: 0o755 });
    writeFileSync(join(bin, "systemctl"), fakeSystemctl, { mode: 0o755 });
    // docker exits FAKE_DOCKER_RC (0 unless set), as a build that failed would.
    writeFileSync(join(bin, "docker"), '#!/bin/sh\n[ -z "$FAKE_CHECKOUT_LOST" ] || mv "$FAKE_REMOTE/bench/bench/fullstack" "$FAKE_REMOTE/missing-$$"\nexit "${FAKE_DOCKER_RC:-0}"\n', { mode: 0o755 });
    for (const stub of ["npm", "npx"]) writeFileSync(join(bin, stub), "#!/bin/sh\nexit 0\n", { mode: 0o755 });
    const bootId = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
    const other = bootId === "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee" ? "bbbbbbbb-bbbb-4ccc-8ddd-eeeeeeeeeeee" : "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const unfinished = (/** @type {string} */ boot) => `t boot\nt start fixture\nt end fixture\nt start count ${boot}\n`;
    const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, FAKE_LOG: join(root, "log"), FAKE_SYSTEMCTL_LOG: join(root, "systemctl"), FAKE_REMOTE: remote, FAKE_HOOK: join(root, "hook") };
    delete env.GIT_DIR;
    delete env.GIT_WORK_TREE;
    const remoteProgress = join(remote, "bench", "bench", "fullstack", "results-r1.progress");
    const remotePeer = join(dirname(remoteProgress), "results-r2.progress");
    const remoteLog = join(remote, "bench", "bench", "fullstack", "results-r1.log");
    const lock = join(remote, "lock", "launch.lock");
    const target = () => { try { return readlinkSync(lock); } catch { return null; } };
    // With `fast`, droplet.mjs waits no minute between the tries of a step (its retry).
    const fastTimers = `data:text/javascript,${encodeURIComponent("const wait = globalThis.setTimeout; globalThis.setTimeout = (f, ms, ...a) => wait(f, ms === 60_000 ? 0 : ms, ...a); const block = Atomics.wait; Atomics.wait = (a, i, v, ms) => block(a, i, v, ms === 60_000 ? 0 : ms);")}`;
    /** @typedef {{ progress?: string | null, peer?: string, extra?: string[], hook?: string, held?: string, fake?: Record<string, string>, fast?: boolean, create?: boolean, detach?: boolean, log?: string, collect?: boolean, stamped?: boolean }} Setup */
    // Lays out the droplet for a launch and returns droplet.mjs's arguments and environment. With
    // `create`, the launch creates its droplet (doctl's stand-in) rather than reusing it with --host.
    // With `collect`, it is a --collect of the round, which finds the droplet DigitalOcean lists
    // under the round's name, as one this run created, and so may delete it.
    const prepare = (/** @type {Setup} */ { progress = null, peer, extra = [], hook, held, fake = {}, fast = false, create = false, detach = true, log = "the droplet's own log\n", collect = false, stamped = true }) => {
      rmSync(remote, { recursive: true, force: true });
      mkdirSync(join(remote, "bench", "bench", "fullstack"), { recursive: true });
      mkdirSync(join(remote, "systemd"), { recursive: true });
      mkdirSync(join(remote, "cgroup"), { recursive: true });
      writeFileSync(join(remote, "uptime"), "600.00 600.00\n");
      writeFileSync(join(remote, "cgroup", "cgroup.controllers"), "cpu io memory pids\n");
      writeFileSync(remoteLog, log);
      if (progress !== null) writeFileSync(remoteProgress, progress);
      if (peer !== undefined) writeFileSync(remotePeer, peer);
      if (extra.includes("--from") && !create && stamped) {
        writeFileSync(join(dirname(remoteLog), ".build-source"), "a".repeat(64) + "\n");
        writeFileSync(join(dirname(remoteLog), "round.mjs"), "previously extracted source\n");
      }
      if (held) {
        mkdirSync(join(remote, "lock"));
        symlinkSync(held, lock);
      }
      rmSync(join(root, "hook"), { force: true });
      if (hook) writeFileSync(join(root, "hook"), hook);
      for (const file of ["log", "systemctl", "started", "jobs", "flips", "download-start"]) rmSync(join(root, file), { force: true });
      for (const app of ["fullstack", "browser", "live"]) rmSync(join(tree, "bench", app, "results"), { recursive: true, force: true });
      rmSync(join(fullstack, "diagnostics"), { recursive: true, force: true });
      const argv = [...(fast ? ["--import", fastTimers] : []), join(fullstack, "droplet.mjs"), "r1", ...(collect ? ["--collect"] : [...(create ? ["--ssh-key", "1"] : ["--host", "203.0.113.9"]), ...extra, ...(detach ? ["--detach"] : [])])];
      return { argv, options: { cwd: tree, encoding: /** @type {const} */ ("utf8"), env: { ...env, ...(create ? { FAKE_DOCTL_CREATE: "1" } : {}), ...(collect ? { FAKE_DOCTL_LIST: "4242 corten-bench-r1 203.0.113.9" } : {}), ...fake } } };
    };
    const callsOf = () => existsSync(join(root, "log")) ? readFileSync(join(root, "log"), "utf8").split("\n=====\n").filter(Boolean) : [];
    /** @param {{ stdout: string, stderr: string, status: number | null }} r */
    const outcome = (r) => {
      const calls = callsOf();
      const units = existsSync(join(root, "systemctl")) ? readFileSync(join(root, "systemctl"), "utf8").trim().split("\n") : [];
      return { ...r, calls, units, started: units.includes("start corten-bench-r1"), progress: existsSync(remoteProgress) ? readFileSync(remoteProgress, "utf8") : null, downloaded: calls.some((c) => c.includes("tar -czf /tmp/results.tgz")), deleted: calls.some((c) => c.startsWith("doctl compute droplet delete")) };
    };
    const launch = (/** @type {Setup} */ setup) => {
      const { argv, options } = prepare(setup);
      return outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
    };
    // A launch interrupted (SIGINT, as Ctrl-C) once `until` holds of its calls so far.
    const interrupted = async (/** @type {Setup} */ setup, /** @type {(calls: string[]) => boolean} */ until) => {
      const { argv, options } = prepare(setup);
      const child = spawn(process.execPath, argv, options);
      let stdout = "";
      let stderr = "";
      child.stdout.on("data", (d) => { stdout += d; });
      child.stderr.on("data", (d) => { stderr += d; });
      const closed = new Promise((done) => child.on("close", (code) => done(code)));
      let seen = false;
      for (const deadline = Date.now() + 90_000; Date.now() < deadline && child.exitCode === null; ) {
        if (until(callsOf())) { seen = true; break; }
        await new Promise((r) => setTimeout(r, 100));
      }
      child.kill("SIGINT");
      const status = /** @type {number | null} */ (await closed);
      return { ...outcome({ stdout, stderr, status }), seen };
    };
    const label = (/** @type {string[]} */ extra) => extra.join(" ") || "new";
    const notStarted = (/** @type {ReturnType<typeof launch>} */ r, /** @type {string} */ what) => {
      assert.ok(!r.started, what);
      assert.ok(!r.calls.some((c) => c.startsWith("scp ")), what);
    };
    const competing = join(root, "competing");
    const duringUpload = join(root, "during-upload");
    // A real second controller runs while the first still owns the checkout but its SSH flock
    // is idle. There is not yet a peer unit for the installed/loaded unit checks to see.
    writeFileSync(duringUpload, [
      `env -u FAKE_COPY_HOOK ${quote(process.execPath)} ${quote(join(fullstack, "droplet.mjs"))} r2 --host 203.0.113.9 --detach > ${quote(competing)} 2>&1`,
      `printf 'exit %s\\n' "$?" >> ${quote(competing)}`,
    ].join("\n"));
    const first = launch({ fake: { FAKE_COPY_HOOK: duringUpload } });
    const second = readFileSync(competing, "utf8");
    assert.match(second, /the launch lock .* is held/, second);
    assert.match(second, /\nexit 1\n$/);
    assert.ok(!first.units.includes("start corten-bench-r2"));
    assert.equal(first.status, 0, first.stderr);
    assert.ok(first.started);

    for (const oldName of ["launch-r1.lock", "launch-r2.lock"]) {
      const setup = prepare({ fast: true, fake: { FAKE_LOAD: "not-found" } });
      mkdirSync(dirname(lock));
      const oldLock = join(dirname(lock), oldName);
      symlinkSync("earlier-controller", oldLock);
      const refused = outcome(spawnSync(process.execPath, setup.argv, { ...setup.options, timeout: 120_000 }));
      assert.notEqual(refused.status, 0);
      assert.match(refused.stderr, /legacy launch reservation/);
      notStarted(refused, oldName);
      assert.ok(!refused.downloaded && !refused.deleted);
      assert.deepEqual(refused.units, [], "legacy custody must refuse before touching a unit");
      assert.equal(readlinkSync(oldLock), "earlier-controller");
      assert.equal(target(), null);
    }

    const peer = launch({ peer: unfinished(bootId) });
    assert.notEqual(peer.status, 0, peer.stdout);
    assert.match(peer.stderr, /results-r2\.progress:.*started again in the boot/);
    assert.equal(peer.progress, null);
    assert.equal(readFileSync(remotePeer, "utf8"), unfinished(bootId));
    assert.ok(!peer.downloaded && !peer.deleted);
    notStarted(peer, "other round's unfinished count");
    assert.equal(target(), null);

    // On another host the launch lock does not apply. Run its controller against the same
    // local checkout after the first archive was checked, but before its transfer reads it.
    const peerHost = join(root, "other-host"), localResults = join(fullstack, "results");
    const uploadHook = join(root, "other-host-while-uploading"), peerOutput = join(root, "other-host-output");
    const sentinel = "source-for-upload.txt", source = join(tree, sentinel);
    const sharing = prepare({ fast: true, fake: { FAKE_UPLOAD_HOOK: uploadHook } });
    cpSync(remote, peerHost, { recursive: true });
    writeFileSync(source, "first archive\n");
    writeFileSync(uploadHook, [
      `printf 'second archive\\n' > ${quote(source)}`,
      `env -u FAKE_UPLOAD_HOOK FAKE_REMOTE=${quote(peerHost)} FAKE_LOG=${quote(join(root, "other-host-calls"))} FAKE_SYSTEMCTL_LOG=${quote(join(root, "other-host-units"))} ${quote(process.execPath)} ${quote(join(fullstack, "droplet.mjs"))} r1 --host 203.0.113.10 --detach > ${quote(peerOutput)} 2>&1`,
    ].join("\n"));
    const uploaded = outcome(spawnSync(process.execPath, sharing.argv, { ...sharing.options, timeout: 120_000 }));
    assert.match(readFileSync(peerOutput, "utf8"), /running round r1/);
    assert.equal(uploaded.status, 0, uploaded.stdout + uploaded.stderr);
    assert.ok(uploaded.started);
    assert.equal(readFileSync(join(remote, "bench", sentinel), "utf8"), "first archive\n");
    assert.equal(readFileSync(join(peerHost, "bench", sentinel), "utf8"), "second archive\n");
    assert.deepEqual(readdirSync(localResults).filter((name) => name.startsWith(".upload")), []);

    const failedUpload = launch({ fast: true, fake: { FAKE_UPLOAD_FAIL: "1" } });
    assert.notEqual(failedUpload.status, 0, failedUpload.stdout);
    assert.equal(failedUpload.calls.filter((c) => c.startsWith("scp ")).length, 3);
    assert.ok(!failedUpload.started);
    assert.deepEqual(readdirSync(localResults).filter((name) => name.startsWith(".upload")), []);

    const cancelled = launch({ fast: true, fake: { FAKE_UPLOAD_INTERRUPT: "1" } });
    assert.equal(cancelled.status, 130, cancelled.stdout + cancelled.stderr);
    assert.ok(!cancelled.started);
    assert.ok(target(), "the SIGINT path must retain the remote launch lock");
    assert.deepEqual(readdirSync(localResults).filter((name) => name.startsWith(".upload")), []);
    rmSync(source);

    for (const extra of [["--from", "count"], []]) {
      // The same boot: refused, with the progress file as it was, nothing uploaded or started, and
      // the lock released.
      const same = launch({ progress: unfinished(bootId), extra });
      assert.notEqual(same.status, 0, `${label(extra)}: ${same.stdout}`);
      assert.match(same.stderr, /round r1 may not start on the droplet at 203\.0\.113\.9: results-r1\.progress: the round stopped in its count step and it started again in the boot its count step started in/, label(extra));
      assert.equal(same.progress, unfinished(bootId), label(extra));
      notStarted(same, label(extra));
      assert.ok(!same.downloaded && !same.deleted, label(extra));
      assert.equal(target(), null, label(extra));
      // Another boot (the droplet rebooted, which ends any perf): the launch goes on and clears the
      // progress file; none of the working tree's progress file or log reaches the droplet; the
      // lock is released once the unit has started.
      const ok = launch({ progress: unfinished(other), extra });
      assert.equal(ok.status, 0, `${label(extra)}: ${ok.stderr}`);
      assert.ok(ok.started, label(extra));
      assert.equal(ok.progress, null, label(extra));
      assert.ok(existsSync(join(remote, "bench", "bench", "fullstack", "round.mjs")), label(extra));
      const stamp = readFileSync(join(dirname(remoteLog), ".build-source"), "utf8");
      if (extra.length) {
        assert.equal(stamp, "a".repeat(64) + "\n");
        assert.equal(readFileSync(join(dirname(remoteLog), "round.mjs"), "utf8"), "previously extracted source\n");
        assert.ok(!ok.calls.some((call) => call.startsWith("scp ") || call.includes("tar -xzf src.tgz")));
        assert.match(readFileSync(join(remote, "bench", "round-r1.sh"), "utf8"), /CONFORM_IMAGES_FROM=unknown(?: |\n)/);
      } else {
        const upload = readFileSync(join(remote, "bench", "src.tgz"));
        assert.equal(stamp, createHash("sha256").update(upload).digest("hex") + "\n");
      }
      assert.equal(readFileSync(remoteLog, "utf8"), extra.length ? "the droplet's own log\n" : "", label(extra));
      assert.equal(target(), null, label(extra));
      assert.ok(!existsSync(`${lock}.cleared`), label(extra));
      // Every step after the custody check that changes the droplet checks the lock first.
      const changes = ok.calls.filter((c) => c.startsWith("ssh ") && !c.includes("cloud-init") && !c.includes("launch release") && !c.includes("passes.json"));
      assert.ok(changes.length >= 5, label(extra));
      for (const c of changes.slice(1)) assert.ok(c.includes("no longer holds"), `${label(extra)}: ${c.slice(0, 200)}`);
    }
    const unstamped = launch({ progress: unfinished(other), extra: ["--from", "count"], stamped: false });
    assert.notEqual(unstamped.status, 0, unstamped.stdout);
    assert.match(unstamped.stderr, /Cannot resume without a stamped source upload/);
    notStarted(unstamped, "unstamped");
    assert.equal(unstamped.progress, unfinished(other));
    const otherSuite = launch({ extra: ["--suite", "browser", "--from", "browser"] });
    assert.notEqual(otherSuite.status, 0, otherSuite.stdout);
    assert.match(otherSuite.stderr, /--from is only for a full-stack round/);
    assert.deepEqual(otherSuite.calls, []);
    // Another launch holds the lock (or a stopped one left it): refused before the unit is even
    // stopped, with how to clear it, and the lock is left as it is.
    const held = launch({ progress: unfinished(other), held: "another-launch" });
    assert.notEqual(held.status, 0, held.stdout);
    assert.match(held.stderr, /the launch lock \S+launch\.lock is held \(another-launch\): another droplet\.mjs is launching on this host/);
    assert.match(held.stderr, /rm \S+launch\.lock\) and launch again/);
    assert.ok(!held.units.some((u) => u.startsWith("stop ")), held.units.join("; "));
    assert.equal(held.progress, unfinished(other));
    notStarted(held, "held");
    assert.equal(target(), "another-launch");
    // Between the custody check and the clear, the round's progress file changes (a round that
    // started meanwhile), or another launch takes the lock: nothing is cleared or started.
    const moved = launch({ progress: unfinished(other), hook: `printf 't start count ${bootId}\\n' >> '${remoteProgress}'\n` });
    assert.notEqual(moved.status, 0, moved.stdout);
    assert.match(moved.stderr, /changed between the launch's custody check and its clear, so nothing is cleared/);
    assert.equal(moved.progress, `${unfinished(other)}t start count ${bootId}\n`);
    notStarted(moved, "progress changed");
    assert.equal(target(), null);
    const taken = launch({ progress: unfinished(other), hook: `rm -f '${lock}' && ln -s another-launch '${lock}'\n` });
    assert.notEqual(taken.status, 0, taken.stdout);
    assert.match(taken.stderr, /this launch no longer holds/);
    assert.equal(taken.progress, unfinished(other));
    notStarted(taken, "lock taken");
    assert.equal(target(), "another-launch");
    // The unit's start runs under the flock the other steps use, after its lock check. Its
    // connection drops once the start has run there: the outcome is not known, so it is not tried
    // again and the lock is left, with how to check the round and remove the lock.
    const dropped = launch({ progress: unfinished(other), fake: { FAKE_DROP_START: "1" } });
    assert.notEqual(dropped.status, 0, dropped.stdout);
    assert.ok(dropped.started, dropped.units.join("; "));
    const starts = dropped.calls.filter((c) => c.includes("systemctl start corten-bench-r1") || c.includes("start settled"));
    assert.equal(starts.length, 1, starts.join("\n---\n"));
    assert.match(starts[0], /flock -E 75 -w \d+ \/tmp\/droplet\.lock/);
    assert.ok(starts[0].includes("no longer holds"), starts[0]);
    assert.match(dropped.stdout, /the start of corten-bench-r1 on the droplet at 203\.0\.113\.9 was not acknowledged, so whether round r1 is running is not known and the launch lock \/var\/lib\/corten-bench\/launch\.lock is left there/);
    assert.match(dropped.stdout, /systemctl status corten-bench-r1/);
    assert.match(dropped.stdout, /rm \/var\/lib\/corten-bench\/launch\.lock/);
    assert.ok(!dropped.calls.some((c) => c.includes("launch release")), "an unacknowledged start released the lock");
    assert.notEqual(target(), null, "an unacknowledged start released the lock");
    assert.notEqual(target(), "another-launch");
    // The round may be running: the droplet is left for a --collect, nothing downloaded from it.
    assert.ok(!dropped.stdout.includes("downloading what it has"), dropped.stdout);
    assert.match(dropped.stdout, /droplet 203\.0\.113\.9 is left as it is \(a round there goes on by itself\)/);
    assert.match(dropped.stdout, /systemctl list-jobs/);
    assert.match(dropped.stdout, /do not run --collect until the unit is running, or no start job for it is queued and it is inactive or failed/);
    // systemctl start returns nonzero, its reply from systemd lost while its job is still queued
    // (the unit inactive until the job runs): not settled, so not tried again, and the lock stays.
    const queued = launch({ progress: unfinished(other), fake: { FAKE_START_RC: "1" } });
    assert.notEqual(queued.status, 0, queued.stdout);
    assert.deepEqual(queued.units.filter((u) => u === "start corten-bench-r1"), ["start corten-bench-r1"], queued.units.join("; "));
    assert.ok(!queued.stdout.includes("start settled"), queued.stdout);
    assert.ok(!queued.stdout.includes("retrying"), queued.stdout);
    assert.match(queued.stdout, /the start of corten-bench-r1 on the droplet at 203\.0\.113\.9 was not acknowledged/);
    assert.match(queued.stdout, /do not run --collect until/);
    assert.ok(!queued.calls.some((c) => c.includes("launch release")), "a start whose job is queued released the lock");
    assert.notEqual(target(), null, "a start whose job is queued released the lock");
    assert.ok(!queued.stdout.includes("downloading what it has"), queued.stdout);
    // The control: the start failed and the unit then reads failed. Nothing read afterwards ties
    // that state to this start, so it is not acknowledged either: one start, no retry, the lock and
    // the droplet left, nothing downloaded, and the operator told how to check.
    const failed = launch({ progress: unfinished(other), fake: { FAKE_START_RC: "1", FAKE_STATE: "failed" }, fast: true });
    assert.notEqual(failed.status, 0, failed.stdout);
    assert.deepEqual(failed.units.filter((u) => u === "start corten-bench-r1"), ["start corten-bench-r1"], failed.units.join("; "));
    assert.ok(!failed.units.slice(failed.units.indexOf("start corten-bench-r1") + 1).some((u) => u.startsWith("list-jobs") || u.startsWith("show -p ActiveState")), failed.units.join("; "));
    assert.ok(!failed.stdout.includes("start settled"), failed.stdout);
    assert.ok(!failed.stdout.includes("retrying"), failed.stdout);
    assert.match(failed.stdout, /the start of corten-bench-r1 on the droplet at 203\.0\.113\.9 was not acknowledged, so whether round r1 is running is not known and the launch lock \/var\/lib\/corten-bench\/launch\.lock is left there/);
    assert.match(failed.stdout, /systemctl list-jobs/);
    assert.match(failed.stdout, /do not run --collect until/);
    assert.match(failed.stdout, /rm \/var\/lib\/corten-bench\/launch\.lock/);
    assert.ok(!failed.calls.some((c) => c.includes("launch release")), "a failed start released the lock");
    assert.notEqual(target(), null, "a failed start released the lock");
    assert.ok(!failed.stdout.includes("downloading what it has"), failed.stdout);
    assert.match(failed.stdout, /droplet 203\.0\.113\.9 is left as it is \(a round there goes on by itself\)/);
    // The lock taken by another launch just before the start (at the unit's daemon-reload): the
    // start step refuses (exit 4) and starts nothing, so it is not an unknown start, and the other
    // launch's lock is left as it is.
    writeFileSync(join(root, "reload-hook"), `rm -f '${lock}' && ln -s another-launch '${lock}'\n`);
    const lost = launch({ progress: unfinished(other), fake: { FAKE_RELOAD_HOOK: join(root, "reload-hook") }, fast: true });
    assert.notEqual(lost.status, 0, lost.stdout);
    assert.ok(lost.units.includes("daemon-reload"), lost.units.join("; "));
    assert.ok(!lost.started, lost.units.join("; "));
    assert.match(lost.stderr, /this launch no longer holds/);
    assert.ok(!lost.stdout.includes("was not acknowledged"), lost.stdout);
    assert.ok(!/retrying \(\d of \d\): the start/.test(lost.stdout), lost.stdout);
    assert.equal(target(), "another-launch");
    // A refusal for custody collects nothing (it would land in the other launch's results) and
    // destroys nothing, even a droplet this launch created; the operator is told how to delete it.
    const refusal = /round r1's launch on the droplet at 203\.0\.113\.9 was refused: another launch holds or took its lock/;
    for (const r of [lost, taken, moved, held]) {
      assert.ok(!r.downloaded, r.calls.join("\n---\n").slice(0, 2000));
      assert.ok(!r.stdout.includes("downloading what it has"), r.stdout);
      assert.match(r.stdout, refusal);
    }
    const lostCreated = launch({ progress: unfinished(other), fake: { FAKE_RELOAD_HOOK: join(root, "reload-hook") }, fast: true, create: true });
    assert.notEqual(lostCreated.status, 0, lostCreated.stdout);
    assert.ok(lostCreated.calls.some((c) => c.startsWith("doctl compute droplet create")), lostCreated.calls.join("\n---\n").slice(0, 2000));
    assert.ok(!lostCreated.started, lostCreated.units.join("; "));
    assert.ok(!lostCreated.downloaded, "a launch that lost its lock downloaded results");
    assert.ok(!lostCreated.deleted, "a launch that lost its lock deleted the droplet");
    assert.match(lostCreated.stdout, refusal);
    assert.match(lostCreated.stdout, /delete it with doctl compute droplet delete 4242 --force/);
    assert.ok(!existsSync(join(fullstack, "results", "r1")), "a launch that lost its lock wrote into the results tree");
    assert.equal(target(), "another-launch");
    // An unfinished count refuses custody even if this command requested creation: there is
    // contradictory state on the host, so it must not try to download or delete it.
    const refusedCreated = launch({ progress: unfinished(bootId), create: true });
    assert.notEqual(refusedCreated.status, 0, refusedCreated.stdout);
    assert.match(refusedCreated.stderr, /round r1 may not start on the droplet/);
    assert.ok(!refusedCreated.downloaded && !refusedCreated.deleted);
    assert.match(refusedCreated.stdout, /was refused: results-r1\.progress:/);
    // The clear's second check only reads: a unit that started again between the custody check and
    // the clear (here, just before the clear) refuses it, without that check stopping the unit.
    // Nothing is cleared, retried, started, downloaded or destroyed.
    const again = launch({ progress: unfinished(other), hook: `: > '${join(root, "started")}'\n`, fake: { FAKE_STARTED: join(root, "started") }, fast: true, create: true });
    assert.notEqual(again.status, 0, again.stdout);
    assert.match(again.stderr, /it is active since the launch's custody check/);
    assert.match(again.stderr, /so nothing is cleared/);
    assert.deepEqual(again.units.filter((u) => /^(stop|disable) /.test(u)), ["disable --quiet corten-bench-r1.service", "stop corten-bench-r1.service"], again.units.join("; "));
    assert.ok(!again.stdout.includes("retrying"), again.stdout);
    assert.equal(again.progress, unfinished(other));
    notStarted(again, "started again before the clear");
    assert.ok(!again.downloaded && !again.deleted, again.calls.join("\n---\n").slice(0, 2000));
    assert.match(again.stdout, refusal);
    assert.equal(target(), null);
    // systemctl start succeeded, but the unit is then not read as active (here is-active fails):
    // the start settled, so it is not tried again and the lock is released, and the launch goes
    // on to watch the round as a started one. Interrupted while the watch reads it running, it has
    // downloaded nothing and destroyed nothing.
    const startedFile = join(root, "started");
    const watched = await interrupted({ progress: unfinished(other), fake: { FAKE_STARTED: startedFile, FAKE_ACTIVE_RC: "3" }, create: true, detach: false }, (calls) => calls.some((c) => c.includes("/proc/uptime") && c.includes("-p Job -p InvocationID")));
    assert.ok(watched.seen, `the launch did not reach the watch: ${watched.stdout}${watched.stderr}`);
    assert.equal(watched.status, 130, `${watched.stdout}${watched.stderr}`);
    assert.deepEqual(watched.units.filter((u) => u === "start corten-bench-r1"), ["start corten-bench-r1"], watched.units.join("; "));
    assert.match(watched.stdout, /start settled 0/);
    assert.match(watched.stdout, /the start of corten-bench-r1 on the droplet at 203\.0\.113\.9 succeeded, but whether the unit was then active could not be confirmed/);
    assert.ok(!watched.stdout.includes("was not acknowledged"), watched.stdout);
    assert.ok(watched.calls.some((c) => c.includes("launch release")), "a settled start kept the lock");
    assert.equal(target(), null);
    assert.ok(!watched.downloaded, "a settled start whose round was not seen to end downloaded results");
    assert.ok(!watched.deleted, "a settled start whose round was not seen to end deleted the droplet");
    assert.ok(!watched.stdout.includes("downloading"), watched.stdout);
    assert.match(watched.stdout, /droplet 203\.0\.113\.9 is left as it is/);
    // With --detach the round is left for --collect, which watches for the same, and the lock is
    // released: the start settled.
    const detached = launch({ progress: unfinished(other), fake: { FAKE_STARTED: startedFile, FAKE_ACTIVE_RC: "3" }, create: true });
    assert.equal(detached.status, 0, `${detached.stdout}${detached.stderr}`);
    assert.match(detached.stdout, /succeeded, but whether the unit was then active could not be confirmed/);
    assert.ok(!detached.downloaded && !detached.deleted, detached.calls.join("\n---\n").slice(0, 2000));
    assert.match(detached.stdout, /collect it with node bench\/fullstack\/droplet\.mjs r1 --collect/);
    assert.equal(target(), null);
    // A start queued for the disabled unit between the custody check and the clear (here, just
    // before the clear), its job waiting while the unit reads inactive with no control group: the
    // clear's read-only check sees the job and refuses without stopping anything, so /bench and the
    // progress file are not cleared, and nothing is started, downloaded or destroyed.
    const jobsFile = join(root, "jobs");
    const queuedStart = launch({ progress: unfinished(other), hook: `printf '4242 corten-bench-r1.service start waiting\\n' > '${jobsFile}'\n`, fake: { FAKE_JOBS: jobsFile }, fast: true, create: true });
    assert.notEqual(queuedStart.status, 0, queuedStart.stdout);
    assert.match(queuedStart.stderr, /a job for it is queued since the launch's custody check \(job 4242\)/);
    assert.match(queuedStart.stderr, /so nothing is cleared/);
    assert.deepEqual(queuedStart.units.filter((u) => /^(stop|disable) /.test(u)), ["disable --quiet corten-bench-r1.service", "stop corten-bench-r1.service"], queuedStart.units.join("; "));
    assert.equal(queuedStart.progress, unfinished(other));
    assert.equal(readFileSync(remoteLog, "utf8"), "the droplet's own log\n");
    notStarted(queuedStart, "start queued before the clear");
    assert.ok(!queuedStart.downloaded && !queuedStart.deleted, queuedStart.calls.join("\n---\n").slice(0, 2000));
    assert.match(queuedStart.stdout, refusal);
    // A custody step whose every reply is lost (here after it refused there: another launch holds
    // the lock, or the progress file changed before the clear) is taken as refused: tried again,
    // then nothing downloaded and the droplet this launch created not destroyed, with how to delete
    // it, as for a refusal that came back.
    const unanswered = /round r1's launch on the droplet at 203\.0\.113\.9 was refused: a step that checks its lock got no answer from the droplet/;
    const silentHeld = launch({ progress: unfinished(other), held: "another-launch", fake: { FAKE_DROP: "another droplet.mjs is launching" }, fast: true, create: true });
    const silentClear = launch({ progress: unfinished(other), hook: `printf 't start count ${bootId}\\n' >> '${remoteProgress}'\n`, fake: { FAKE_DROP: "so nothing is cleared" }, fast: true, create: true });
    for (const [what, r, pattern] of /** @type {const} */ ([["custody check", silentHeld, "another droplet.mjs is launching"], ["clear", silentClear, "so nothing is cleared"]])) {
      assert.notEqual(r.status, 0, `${what}: ${r.stdout}`);
      assert.equal(r.calls.filter((c) => c.startsWith("ssh ") && c.includes(pattern)).length, 3, `${what}: tried three times`);
      assert.ok(r.calls.some((c) => c.startsWith("doctl compute droplet create")), what);
      assert.ok(!r.started, `${what}: ${r.units.join("; ")}`);
      assert.ok(!r.downloaded, `${what}: downloaded results`);
      assert.ok(!r.deleted, `${what}: deleted the droplet`);
      assert.match(r.stdout, unanswered, what);
      assert.match(r.stdout, /delete it with doctl compute droplet delete 4242 --force/, what);
    }
    assert.equal(target(), null);
    assert.notEqual(silentClear.progress, null, "an unanswered clear's progress file was cleared");
    // Another launch's step holds the droplet's flock past this launch's wait for its custody
    // check (here a second): the check never ran, so whether it would have refused is not known,
    // and it is taken as refused, as an unanswered one is. Tried again, then nothing started,
    // downloaded or destroyed, with how to delete the droplet this launch created.
    const holding = join(root, "holding");
    rmSync(holding, { force: true });
    const busy = prepare({ progress: unfinished(other), fake: { FAKE_FLOCK_WAIT: "1" }, fast: true, create: true });
    // flock -o: only flock holds the lock, not the command; the group is ended below.
    const holder = spawn("flock", ["-o", join(remote, "droplet.lock"), "-c", `: > '${holding}'; sleep 60`], { detached: true, stdio: "ignore" });
    let flockBusy;
    try {
      for (const deadline = Date.now() + 10_000; !existsSync(holding) && Date.now() < deadline; ) await new Promise((r) => setTimeout(r, 50));
      assert.ok(existsSync(holding), "the flock holder did not take the lock");
      flockBusy = outcome(spawnSync(process.execPath, busy.argv, { ...busy.options, timeout: 120_000 }));
    } finally {
      // Its leader is not yet reaped (it sleeps a minute), so the group is still its own.
      if (holder.exitCode === null && holder.signalCode === null && holder.pid) process.kill(-holder.pid, "SIGKILL");
    }
    assert.notEqual(flockBusy.status, 0, flockBusy.stdout);
    assert.equal(flockBusy.calls.filter((c) => c.startsWith("ssh ") && c.includes("another droplet.mjs is launching")).length, 3, "the custody check was not tried three times");
    assert.ok(flockBusy.calls.some((c) => c.startsWith("doctl compute droplet create")), "no droplet was created");
    assert.ok(!flockBusy.started, flockBusy.units.join("; "));
    assert.ok(!flockBusy.downloaded, "a custody check with no turn at the flock downloaded results");
    assert.ok(!flockBusy.deleted, "a custody check with no turn at the flock deleted the droplet");
    assert.match(flockBusy.stdout, /round r1's launch on the droplet at 203\.0\.113\.9 was refused: a step that checks its lock got no turn at the droplet's flock within its wait/);
    assert.match(flockBusy.stdout, /delete it with doctl compute droplet delete 4242 --force/);
    assert.equal(flockBusy.progress, unfinished(other));
    assert.equal(target(), null);
    await t.test("a failed build destroys its own empty droplet only while retaining host custody", () => {
      const owner = join(root, "failed-build-delete-owner");
      const r = launch({ progress: unfinished(other), fake: { FAKE_DOCKER_RC: "1", FAKE_DELETE_OWNER: owner }, fast: true, create: true });
      assert.notEqual(r.status, 0, r.stdout);
      assert.match(r.stderr, /docker build/);
      assert.ok(!r.started && !r.downloaded);
      assert.ok(r.deleted, r.stdout + r.stderr);
      const heldAtDelete = readFileSync(owner, "utf8").trim();
      assert.ok(heldAtDelete && heldAtDelete === target(), "a failed build dispatched DELETE without its held reservation");
    });
    await t.test("a failed build with an unreadable checkout does not authorize cleanup", () => {
      const r = launch({ progress: unfinished(other), fake: { FAKE_DOCKER_RC: "1", FAKE_CHECKOUT_LOST: "1" }, fast: true, create: true });
      assert.notEqual(r.status, 0, r.stdout + r.stderr);
      assert.match(r.stderr, /docker build/);
      assert.match(r.stdout, /could not confirm the ended unit and original reservation for failed-launch cleanup/);
      assert.ok(!r.started && !r.downloaded && !r.deleted);
      assert.equal(target(), null, "no start or DELETE was sent, so only this controller's lock may be released");
    });
    // The watch collects a round only once its unit reads inactive or failed with no job queued
    // for it: the log's "all done" alone, printed before the unit's process exits or kept by a
    // round resumed with --from, is not the round's end. A --collect that finds the unit active, a
    // start queued, or its state or job queue unreadable, downloads and destroys nothing and says
    // where the round is (exit 3).
    const done = "2026-11-27T00:00:00.000Z all done\n";
    for (const [what, fake, said] of /** @type {const} */ ([
      ["active", { FAKE_STATE: "active" }, /round r1 is still running/],
      ["start queued", { FAKE_JOBS: jobsFile }, /round r1 is still running/],
      ["state unreadable", { FAKE_STATE_FAIL: "1" }, /whether round r1 has ended is not known: the state of corten-bench-r1 or its job queue could not be read, so nothing is downloaded or destroyed/],
      ["snapshot without its job", { FAKE_JOBS_FAIL: "1" }, /whether round r1 has ended is not known/],
    ])) {
      const { argv, options } = prepare({ log: done, collect: true, fake });
      if (what === "start queued") writeFileSync(jobsFile, "4242 corten-bench-r1.service start waiting\n");
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 3, `${what}: ${r.stdout}${r.stderr}`);
      assert.match(r.stdout, said, what);
      assert.ok(!r.downloaded, `${what}: downloaded results`);
      assert.ok(!r.deleted, `${what}: deleted the droplet`);
      assert.match(r.stdout, /droplet 203\.0\.113\.9 is left as it is/, what);
    }
    // An ended unit from a previous attempt does not prove that the shared host is idle.
    for (const reservation of ["launch.lock", "launch-r2.lock"]) await t.test(`collect refuses ${reservation}`, () => {
      const { argv, options } = prepare({ log: done, collect: true, fast: true });
      mkdirSync(dirname(lock));
      const heldPath = join(dirname(lock), reservation);
      symlinkSync("other-controller", heldPath);
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 3);
      assert.ok(!r.downloaded && !r.deleted, "the named unit is ended but another controller holds custody");
      assert.equal(readlinkSync(heldPath), "other-controller");
    });
    await t.test("collect refuses a peer unit even without a competing launch reservation", () => {
      const { argv, options } = prepare({ log: done, collect: true });
      writeFileSync(join(remote, "systemd", "corten-bench-r2.service"), "");
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 3, r.stdout + r.stderr);
      assert.ok(!r.downloaded && !r.deleted);
      assert.equal(target(), null, "the refused collector should release only its own reservation");
    });
    await t.test("collect does not download or delete when an unloaded peer is in the installed unit inventory", () => {
      const { argv, options } = prepare({ log: done, collect: true, fake: { FAKE_INSTALLED: "corten-bench-r2.service enabled enabled" } });
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 3, r.stdout + r.stderr);
      assert.ok(!r.downloaded && !r.deleted);
      assert.equal(target(), null);
    });
    await t.test("a replacement reservation during download prevents delete and survives cleanup", () => {
      const { argv, options } = prepare({ log: done, collect: true });
      const hook = join(root, "replace-during-copy");
      writeFileSync(hook, `ln -sfT other-controller ${quote(lock)}\n`);
      options.env.FAKE_COPY_HOOK = hook;
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 3, r.stdout + r.stderr);
      assert.ok(r.downloaded && !r.deleted);
      assert.equal(target(), "other-controller");
    });
    const browserProducts = { fullstack: ["browser.json"], browser: ["ops.json", "ssr.json", "dashboard.json", "summary.json"] };
    const writeBrowserProducts = (/** @type {string} */ dir, /** @type {keyof typeof browserProducts} */ half) => {
      for (const name of browserProducts[half]) writeFileSync(join(dir, name), "{}\n");
    };
    const prepareSuiteCollection = (/** @type {"live" | "harden" | "browser"} */ suite) => {
      const { argv, options } = prepare({ collect: true, fast: true, log: suite === "browser" ? "browser suite done\n" : done });
      argv.push("--suite", suite);
      options.env.FAKE_DOCTL_LIST = `4242 corten-bench-${suite}-r1 203.0.113.9`;
      const guard = join(remote, "lock", "start-round.sh");
      mkdirSync(dirname(guard), { recursive: true });
      writeFileSync(guard, launchGuard({ token: "original-launch" }));
      const fragment = join(remote, "systemd", "corten-bench-r1.service");
      const dir = suite === "live" ? "live" : "fullstack";
      writeFileSync(fragment, unit({ description: `corten benchmark round r1 (${suite})`, script: "/bench/round-r1.sh", log: `/bench/bench/${dir}/results-r1.log`, atBoot: false, hours: 5 }));
      for (const app of [suite === "live" ? "live" : "fullstack", ...(suite === "browser" ? ["browser"] : [])]) {
        const dir = join(remote, "bench", "bench", app);
        const result = join(dir, "results", "r1");
        mkdirSync(result, { recursive: true });
        writeFileSync(join(dir, "results-r1.log"), suite === "browser" ? "browser suite done\n" : done);
        writeFileSync(join(result, "marker.txt"), app);
        if (suite === "browser" && (app === "fullstack" || app === "browser")) {
          writeBrowserProducts(result, app);
        }
        if (suite === "harden") writeFileSync(join(result, "hardening.json"), "{}\n");
      }
      const result = suite === "live" ? join(tree, "bench", "live", "results", "r1") : join(fullstack, "results", ".suites", suite, "r1");
      const outputs = suite === "browser" ? [result, join(tree, "bench", "browser", "results", "r1")] : [result];
      return { argv, options, outputs, fragment, guard };
    };
    for (const suite of /** @type {const} */ (["live", "harden", "browser"])) {
      await t.test(`${suite} saves a diagnostic archive but publishes nothing when the last copy loses custody`, () => {
        const { argv, options, outputs } = prepareSuiteCollection(suite);
        const hook = join(root, "replace-on-last-suite-copy");
        writeFileSync(hook, `${suite === "browser" ? '[ -e "$FAKE_REMOTE/first-suite-copy" ] || { touch "$FAKE_REMOTE/first-suite-copy"; exit 0; }\n' : ""}ln -sfT suite-peer ${quote(lock)}\n`);
        options.env.FAKE_COPY_HOOK = hook;
        const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
        assert.equal(r.status, 3, r.stdout + r.stderr);
        assert.equal(r.calls.filter((c) => c.startsWith("scp ")).length, outputs.length);
        assert.equal(target(), "suite-peer");
        assert.ok(!r.deleted);
        for (const output of outputs) assert.ok(!existsSync(output), "a result was published without custody");
        assert.equal((r.stdout.match(/archive kept at /g) ?? []).length, outputs.length);
      });
      await t.test(`${suite} publishes after a complete download with unchanged custody`, () => {
        const { argv, options, outputs } = prepareSuiteCollection(suite);
        const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
        assert.equal(r.status, 0, r.stdout + r.stderr);
        assert.ok(r.deleted);
        for (const output of outputs) assert.ok(existsSync(join(output, "marker.txt")));
      });
    }
    await t.test("a failed cd cannot package results from the SSH working directory", () => {
      const { argv, options, outputs } = prepareSuiteCollection("live");
      const wrongResult = join(remote, "results", "r1");
      mkdirSync(wrongResult, { recursive: true });
      writeFileSync(join(wrongResult, "marker.txt"), "wrong checkout");
      options.env.FAKE_ARCHIVE_CD_FAIL = "1";
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.notEqual(r.status, 0, r.stdout + r.stderr);
      assert.ok(r.downloaded && !r.deleted);
      assert.ok(!r.calls.some((c) => c.startsWith("scp ")), "copied an archive from the wrong directory");
      assert.ok(!existsSync(outputs[0]));
    });
    await t.test("a Browser archive missing the round directory authorizes neither publish nor delete", () => {
      const { argv, options, outputs } = prepareSuiteCollection("browser");
      options.env.FAKE_BAD_SECOND_ARCHIVE = "1";
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.notEqual(r.status, 0, r.stdout + r.stderr);
      assert.equal(r.calls.filter((c) => c.startsWith("scp ")).length, 2);
      assert.equal((r.stdout.match(/archive kept at /g) ?? []).length, 2);
      assert.ok(!r.deleted, "an archive without the round directory authorized DELETE");
      for (const output of outputs) assert.ok(!existsSync(output));
      assert.match(r.stderr, /archive does not contain the round directory/);
    });
    await t.test("Browser collection cannot turn a missing producer result into a completed second half", () => {
      const { argv, options, outputs } = prepareSuiteCollection("browser");
      const missing = join(remote, "bench", "bench", "browser", "results", "r1");
      rmSync(join(missing, "marker.txt"));
      for (const file of browserProducts.browser) rmSync(join(missing, file));
      rmdirSync(missing);
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.ok(!r.deleted, "a synthesized producer directory authorized DELETE");
      assert.notEqual(r.status, 0, r.stdout + r.stderr);
      assert.ok(!existsSync(missing), "collection created the missing producer directory");
      for (const output of outputs) assert.ok(!existsSync(output));
      assert.match(r.stdout, /archive kept at /);
      assert.match(r.stderr, /Browser producer round directory is absent/);
    });
    for (const half of /** @type {const} */ (["fullstack", "browser"])) {
      await t.test(`a diagnostics-only Browser ${half} directory authorizes neither publish nor delete`, () => {
        const { argv, options, outputs } = prepareSuiteCollection("browser");
        const result = join(remote, "bench", "bench", half, "results", "r1");
        for (const file of ["marker.txt", ...browserProducts[half]]) rmSync(join(result, file));
        writeFileSync(join(result, "run.log"), done);
        writeFileSync(join(result, "host.txt"), "old collector diagnostics\n");
        const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
        assert.notEqual(r.status, 0, r.stdout + r.stderr);
        assert.ok(!r.deleted, "diagnostics alone authorized DELETE");
        for (const output of outputs) assert.ok(!existsSync(output));
        assert.equal((r.stdout.match(/archive kept at /g) ?? []).length, 2);
        assert.match(r.stderr, /Browser producer evidence is missing or unusable/);
      });
    }
    for (const invalid of ["empty", "symlink"]) {
      await t.test(`a Browser producer file that is ${invalid === "empty" ? "empty" : "a symlink"} authorizes neither publish nor delete`, () => {
        const { argv, options, outputs } = prepareSuiteCollection("browser");
        const file = join(remote, "bench", "bench", "browser", "results", "r1", "ops.json");
        if (invalid === "empty") writeFileSync(file, "");
        else {
          rmSync(file);
          symlinkSync("summary.json", file);
        }
        const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
        assert.notEqual(r.status, 0, r.stdout + r.stderr);
        assert.ok(!r.deleted && outputs.every((output) => !existsSync(output)));
        const archives = [...r.stdout.matchAll(/archive kept at ([^\n]+)/g)].map((m) => m[1]);
        assert.equal(archives.length, 2);
        for (const archive of archives) assert.ok(existsSync(archive));
        assert.match(r.stderr, /Browser producer evidence is missing or unusable \(browser\/ops\.json\)/);
      });
    }
    for (const census of ["empty", "multiple", "unreadable"]) {
      await t.test(`a lost create with ${census} census retains the exact reconciliation tag`, () => {
        const r = launch({ create: true, fast: true, fake: { FAKE_CREATE_CENSUS: census } });
        assert.notEqual(r.status, 0, r.stdout + r.stderr);
        const creates = r.calls.filter((c) => c.startsWith("doctl compute droplet create"));
        assert.equal(creates.length, 1);
        const tag = /--tag-names corten-bench,(corten-bench-run-[a-z0-9-]+)/.exec(creates[0])?.[1];
        assert.ok(tag);
        assert.ok(!r.deleted && !r.calls.some((c) => c.startsWith("doctl compute tag delete")), "unacknowledged create allowed a delete");
        assert.ok(r.stdout.includes(`doctl compute droplet list --tag-name ${tag}`));
      });
    }
    await t.test("an occupied Browser destination is not overlaid and prevents first-half publication", () => {
      const { argv, options, outputs } = prepareSuiteCollection("browser");
      mkdirSync(outputs[1], { recursive: true });
      const existing = join(outputs[1], "existing.txt");
      writeFileSync(existing, "keep me");
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 1, r.stdout + r.stderr);
      assert.ok(!existsSync(outputs[0]));
      assert.deepEqual(readdirSync(outputs[1]), ["existing.txt"]);
      assert.equal(readFileSync(existing, "utf8"), "keep me");
      assert.equal((r.stdout.match(/archive kept at /g) ?? []).length, 2);
    });
    await t.test("a failed second Browser rename preserves both archives and never overlays the first result on retry", () => {
      const { argv, options, outputs } = prepareSuiteCollection("browser");
      const fault = `import fs from "node:fs"; import {syncBuiltinESMExports} from "node:module";
const rename = fs.renameSync;
fs.renameSync = (from, to) => { if (to === ${JSON.stringify(outputs[1])}) throw Object.assign(new Error("fixture: second Browser rename"), {code: "EXDEV"}); rename(from, to); };
syncBuiltinESMExports();`;
      const failed = outcome(spawnSync(process.execPath, ["--import", `data:text/javascript,${encodeURIComponent(fault)}`, ...argv], { ...options, timeout: 120_000 }));
      assert.notEqual(failed.status, 0, failed.stdout + failed.stderr);
      assert.match(failed.stderr, /fixture: second Browser rename/);
      assert.match(failed.stdout, /Browser publication did not complete/);
      const archives = [...failed.stdout.matchAll(/archive kept at ([^\n]+)/g)].map((m) => m[1]);
      assert.equal(archives.length, 2);
      for (const archive of archives) assert.ok(existsSync(archive));
      const marker = join(outputs[0], "marker.txt");
      assert.equal(readFileSync(marker, "utf8"), "fullstack");
      assert.ok(!existsSync(outputs[1]) && !failed.deleted);
      assert.equal(target(), null);

      writeFileSync(marker, "keep this result");
      rmSync(join(root, "log"));
      const retry = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(retry.status, 1, retry.stdout + retry.stderr);
      assert.match(retry.stdout, /occupied destination/);
      assert.equal(retry.calls.filter((c) => c.startsWith("scp ")).length, 2);
      assert.equal(readFileSync(marker, "utf8"), "keep this result");
      assert.ok(!existsSync(outputs[1]));
      for (const archive of archives) assert.ok(existsSync(archive));
    });
    await t.test("an ended boot-enabled legacy unit is collected only into diagnostics", () => {
      const { argv, options, outputs, fragment } = prepareSuiteCollection("live");
      writeFileSync(fragment, "[Service]\nExecStart=/bin/bash /bench/round-r1.sh\n[Install]\nWantedBy=multi-user.target\n");
      options.env.FAKE_ENABLED = "enabled";
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.ok(!r.deleted, "an inactive snapshot alone authorized DELETE of a legacy boot-enabled unit");
      assert.equal(r.status, 3, r.stdout + r.stderr);
      assert.ok(r.downloaded && !existsSync(outputs[0]), r.stdout + r.stderr);
      assert.match(r.stdout, /archive kept at /);
      assert.match(r.stdout, /could not prove the installed unit is fenced from a boot start/);
      assert.ok(!r.units.some((u) => /^(disable|stop) /.test(u)), r.units.join("\n"));
    });
    for (const change of ["guard", "unit", "drop-in", "unloaded change"]) {
      await t.test(`automatic deletion refuses an otherwise ended unit with a changed ${change}`, () => {
        const { argv, options, outputs, fragment, guard } = prepareSuiteCollection("live");
        if (change === "guard") writeFileSync(guard, readFileSync(guard, "utf8").replace('owner=$(readlink', 'false || owner=$(readlink'));
        if (change === "unit") writeFileSync(fragment, readFileSync(fragment, "utf8").replace("Environment=HOME=/root", "Environment=HOME=/root\nExecStartPre=/bin/true"));
        if (change === "drop-in") options.env.FAKE_DROP_INS = "/etc/systemd/system/corten-bench-r1.service.d/override.conf";
        if (change === "unloaded change") options.env.FAKE_NEEDS_RELOAD = "yes";
        const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
        assert.equal(r.status, 3, r.stdout + r.stderr);
        assert.ok(!r.deleted && !existsSync(outputs[0]));
        assert.match(r.stdout, /archive kept at /);
        assert.match(r.stdout, /could not prove the installed unit is fenced from a boot start/);
      });
    }
    for (const makeGuarded of [false, true]) {
      await t.test(`a boot fence ${makeGuarded ? "repaired" : "lost"} during copy cannot authorize publication or deletion`, () => {
        const { argv, options, outputs, guard } = prepareSuiteCollection("live");
        const saved = join(root, "guard-copy");
        writeFileSync(saved, readFileSync(guard));
        if (makeGuarded) writeFileSync(guard, "# initially unproved\n");
        const hook = join(root, "change-guard-after-copy");
        writeFileSync(hook, makeGuarded ? `cp ${quote(saved)} ${quote(guard)}\n` : `printf '# replaced\\n' > ${quote(guard)}\n`);
        options.env.FAKE_COPY_HOOK = hook;
        const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
        assert.equal(r.status, 3, r.stdout + r.stderr);
        assert.ok(!r.deleted && !existsSync(outputs[0]));
        assert.match(r.stdout, /archive kept at /);
        assert.match(r.stdout, /could not prove the installed unit is fenced from a boot start/);
      });
    }
    await t.test("an unacknowledged delete reports failure and retains the collector's custody", () => {
      const { argv, options, outputs } = prepareSuiteCollection("live");
      options.env.FAKE_DELETE_ALWAYS_FAIL = "1";
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 3, r.stdout + r.stderr);
      assert.equal(r.calls.filter((c) => c.startsWith("doctl compute droplet delete")).length, 3);
      assert.match(target() ?? "", /^collect-[\da-f-]+$/);
      assert.ok(existsSync(join(outputs[0], "marker.txt")));
      assert.match(r.stdout, /could not delete droplet 4242: the reservation is retained/);
    });
    await t.test("an unanswered collect watch cannot reboot a host", () => {
      const { argv, options } = prepare({ log: done, collect: true, fast: true, held: "launching",
        fake: { FAKE_DROP_WATCH: "1", FAKE_DOCTL_ACCOUNT: "1" } });
      argv.push("--stall", "0.00001");
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.notEqual(r.status, 0);
      assert.ok(!r.calls.some((call) => call.startsWith("doctl compute droplet-action power-cycle")));
      assert.ok(!r.downloaded && !r.deleted);
      assert.equal(target(), "launching");
    });
    // The control: the unit inactive with no job queued and the log all done is a finished round,
    // downloaded and its droplet destroyed.
    const deleteOwner = join(root, "delete-owner");
    const finished = launch({ log: done, collect: true, fake: { FAKE_DELETE_OWNER: deleteOwner } });
    assert.match(finished.stdout, /downloading the results/, `${finished.stdout}${finished.stderr}`);
    assert.ok(finished.downloaded, finished.calls.join("\n---\n").slice(0, 2000));
    assert.ok(finished.deleted, finished.calls.join("\n---\n").slice(0, 2000));
    assert.match(readFileSync(deleteOwner, "utf8"), /^collect-[a-f0-9-]+\n$/);
    assert.equal(finished.status, 1);
    assert.ok(!existsSync(join(fullstack, "results", "r1")));
    const legacy = (/** @type {string} */ timestamp) => timestamp + " finished\n";
    for (const [label, original, phase, change, status, deletes] of /** @type {const} */ ([
      ["legacy finish changed before delete", legacy("t1"), "COPY", "echo 't2 finished' > \"$p\"", 3, 0],
      ["legacy finish became failed", legacy("t1"), "COPY", "echo 't2 failed' > \"$p\"", 3, 0],
      ["legacy finish changed after first delete failed", legacy("t1"), "DELETE", "echo 't2 finished' > \"$p\"", 3, 1],
      ["unchanged legacy finish allows a delete retry", legacy("t1"), "DELETE", ":", 1, 2],
      ["confirmed absent progress stays absent", null, "COPY", ":", 1, 1],
      ["absent progress becomes unreadable", null, "COPY", "mkdir -- \"$p\"", 3, 0],
      ["unreadable progress is not an absent baseline", "directory", "COPY", "rmdir -- \"$p\"", 3, 0],
      ["failed progress read with matching bytes", legacy("t1"), "COPY", 'touch "$FAKE_REMOTE/progress-read-error"', 3, 0],
      ["failed lookup does not confirm absence", null, "COPY", 'touch "$FAKE_REMOTE/progress-lookup-error"', 3, 0],
    ])) await t.test(label, () => {
      const { argv, options } = prepare({ log: done, progress: original === "directory" ? null : original, collect: true });
      if (original === "directory") mkdirSync(remoteProgress);
      const hook = join(root, "progress-hook");
      writeFileSync(hook, "p=" + quote(remoteProgress) + "\n" + change + "\n");
      Object.assign(options.env, { ["FAKE_" + phase + "_HOOK"]: hook });
      if (phase === "DELETE") argv.unshift("--import", "data:text/javascript,Atomics.wait%20%3D%20()%20%3D%3E%20'timed-out'");
      const r = spawnSync(process.execPath, argv, { ...options, timeout: 120_000 });
      const out = r.stdout + r.stderr;
      assert.match(out, /archive kept at/, out);
      assert.ok(!existsSync(join(fullstack, "results", "r1")), out);
      assert.equal(callsOf().filter((c) => c.startsWith("doctl compute droplet delete")).length, deletes, out);
      assert.equal(r.status, status, out);
      if (phase === "DELETE" && deletes === 1) assert.match(target() ?? "", /^collect-/, "uncertain deletion must leave custody intact");
    });
    for (const mode of ["failed", "plain finish", "torn finish", "different run", "occupied", "new start", "new finish", "archive replacement", "legacy replacement", "after publish", "after delete error", "no count", "new count", "stale summary"]) {
      const local = join(fullstack, "results", "r1");
      const remoteResult = join(dirname(remoteProgress), "results", "r1");
      const { argv, options } = prepare({ log: done, collect: true });
      const id = beginCount(remoteResult);
      const old = JSON.stringify({ "corten/json": countRows(123456) });
      const instructions = join(remoteResult, "instructions.json");
      writeFileSync(instructions, old);
      writeFileSync(join(remoteResult, "other-raw.txt"), "partial evidence\n");
      if (["occupied", "new start", "new finish", "after publish", "after delete error", "new count", "stale summary"].includes(mode)) {
        const file = join(root, "fresh.json");
        writeFileSync(file, JSON.stringify({ "corten/json": countRows(1000) }));
        admitCount(remoteResult, id, file, ["corten/json"], 3);
        writeFileSync(join(remoteResult, "summary.json"), JSON.stringify({
          countAdmission: countIdentity(readCount(remoteResult)),
          instructions: { "corten/json": { user: mode === "stale summary" ? 123456 : 1000, kernel: 1000, kernelLoad: "second", runs: 3, failed: 0 } },
        }));
      } else writeFileSync(join(remoteResult, "summary.json"), JSON.stringify({
        countAdmission: countIdentity(readCount(remoteResult)), instructions: mode === "no count" ? {} : { "corten/json": { user: 123456 } },
      }));
      writeFileSync(remoteProgress, `t boot ${id}\n` + (mode === "failed" ? "t failed\n" : ["plain finish", "legacy replacement"].includes(mode) ? "t finished\n"
        : `t finished ${mode === "different run" ? "0".repeat(32) : id}${mode === "torn finish" ? "" : "\n"}`));
      if (mode === "occupied") {
        mkdirSync(local, { recursive: true });
        writeFileSync(join(local, "instructions.json"), old);
      }
      if (mode === "new start") {
        const duringCopy = join(root, "start-after-count-copy");
        writeFileSync(duringCopy, `touch ${quote(startedFile)}\n`);
        Object.assign(options.env, { FAKE_STARTED: startedFile, FAKE_COPY_HOOK: duringCopy });
      }
      if (["new finish", "archive replacement", "legacy replacement"].includes(mode)) Object.assign(options.env, { FAKE_PROGRESS_AFTER_COPY: "0".repeat(32) });
      if (mode === "new finish") Object.assign(options.env, { FAKE_RESTORE_FINISH: id });
      if (mode === "after publish") Object.assign(options.env, { FAKE_PROGRESS_AFTER_PUBLISH: remoteProgress });
      if (mode === "after delete error") {
        argv.unshift("--import", "data:text/javascript,Atomics.wait%20%3D%20()%20%3D%3E%20'timed-out'");
        Object.assign(options.env, { FAKE_CHANGE_ON_DELETE: "0".repeat(32) });
      }
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      const message = `${mode}: ${r.stdout}${r.stderr}`;
      const changed = ["new start", "new finish", "archive replacement", "legacy replacement", "after publish", "after delete error"].includes(mode);
      if (mode === "new finish") assert.equal(r.progress, `t finished ${id}\n`, "the old finish returned after the contradictory snapshot");
      assert.equal(r.status, changed ? 3 : mode === "no count" || mode === "new count" ? 0 : 1, message);
      assert.equal(r.calls.filter((c) => c.startsWith("doctl compute droplet delete")).length, changed && mode !== "after delete error" ? 0 : 1, message);
      const kept = join(fullstack, "diagnostics");
      const [entry] = readdirSync(kept);
      const archive = join(kept, entry, "results.tgz");
      const raw = (/** @type {string} */ name) => spawnSync("tar", ["-xOzf", archive, `r1/${name}`], { encoding: "utf8" }).stdout;
      assert.equal(raw("other-raw.txt"), "partial evidence\n", message);
      if (mode === "no count") {
        assert.equal(raw("instructions.json"), old, message);
        assert.ok(!existsSync(join(local, "instructions.json")), message);
        assert.equal(readCount(local)?.rows, null, message);
      } else if (["new count", "after publish", "after delete error"].includes(mode)) assert.equal(readCount(local)?.rows["corten/json"][0].userPerRequest, 1000, message);
      else if (mode === "stale summary") {
        assert.ok(!existsSync(local), message);
        assert.equal(JSON.parse(raw("instructions.json"))["corten/json"][0].userPerRequest, 1000, message);
        assert.equal(JSON.parse(raw("summary.json")).instructions["corten/json"].user, 123456, message);
      }
      else if (mode === "occupied") {
        assert.equal(readFileSync(join(local, "instructions.json"), "utf8"), old, message);
        assert.deepEqual(readdirSync(local), ["instructions.json"], message);
      } else assert.ok(!existsSync(local), message);
    }
    // A local save failure on --attach reaches the fallback partial-download path. It cannot
    // collect from or delete a replacement finish, even with the same ended unit snapshot.
    {
      const original = "1".repeat(32);
      const { argv, options } = prepare({ collect: true, progress: `t finished ${original}\n`, log: done, fake: { FAKE_PROGRESS_AFTER_COPY: "0".repeat(32) } });
      argv[argv.indexOf("--collect")] = "--attach";
      const fault = 'import fs from "node:fs"; import {syncBuiltinESMExports} from "node:module"; const sync = fs.fsyncSync; fs.fsyncSync = (...args) => { fs.fsyncSync = sync; syncBuiltinESMExports(); throw Error("fixture: archive sync failed"); }; syncBuiltinESMExports();';
      argv.unshift("--import", `data:text/javascript,${encodeURIComponent(fault)}`);
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.notEqual(r.status, 0);
      assert.match(r.stderr, /fixture: archive sync failed/);
      assert.equal(r.progress, `t finished ${"0".repeat(32)}\n`);
      assert.equal(r.calls.filter((c) => c.startsWith("scp ")).length, 1, r.stdout);
      assert.ok(!r.deleted, r.stdout);
    }
    // A managed directory appears during the suite's first scp, after any local preflight
    // but before tar extracts. Neither suite's Fullstack-side files may enter that directory.
    for (const suite of ["browser", "harden"]) {
      const { argv, options } = prepare({ log: suite === "browser" ? "browser suite done\n" : done, collect: true });
      argv.push("--suite", suite);
      const local = join(fullstack, "results", "r1");
      const ready = join(root, "ready-result");
      const id = beginCount(ready);
      writeFileSync(join(ready, "summary.json"), JSON.stringify({ countAdmission: countIdentity(readCount(ready)), instructions: {} }));
      const suiteDir = join(dirname(remoteProgress), "results", "r1");
      mkdirSync(suiteDir, { recursive: true });
      writeFileSync(join(suiteDir, "summary.json"), '{"sentinel":123456}');
      writeFileSync(join(suiteDir, "hardening.json"), "{}");
      if (suite === "browser") {
        writeBrowserProducts(suiteDir, "fullstack");
        const browser = join(remote, "bench", "bench", "browser", "results", "r1");
        mkdirSync(browser, { recursive: true });
        writeBrowserProducts(browser, "browser");
        writeFileSync(join(browser, "separate.txt"), "browser results");
      }
      Object.assign(options.env, { FAKE_READY_RESULT: ready, FAKE_RESULT: local, FAKE_DOCTL_LIST: `4242 corten-bench-${suite}-r1 203.0.113.9` });
      const r = outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
      assert.equal(r.status, 0, r.stdout + r.stderr);
      assert.ok(r.deleted && r.downloaded);
      assert.deepEqual(readdirSync(local).sort(), ["count-admission.json", "summary.json"]);
      assert.equal(checkCountCollection(local, id)?.id, id);
      assert.equal(readFileSync(join(fullstack, "results", ".suites", suite, "r1", "summary.json"), "utf8"), '{"sentinel":123456}');
      if (suite === "browser") assert.equal(readFileSync(join(tree, "bench", "browser", "results", "r1", "separate.txt"), "utf8"), "browser results");
    }
    // A launch whose start settled but whose unit was not then read as active, going on from a step
    // with the earlier run's "all done" still in its log: the watch reads the unit active and keeps
    // watching; interrupted after three looks it has downloaded and destroyed nothing.
    const keptMarker = await interrupted({ progress: unfinished(other), extra: ["--from", "count"], log: done, fake: { FAKE_STARTED: startedFile, FAKE_ACTIVE_RC: "3" }, create: true, detach: false, fast: true }, (calls) => calls.filter((c) => c.includes("/proc/uptime")).length >= 3);
    assert.ok(keptMarker.seen, `the watch did not look three times: ${keptMarker.stdout}${keptMarker.stderr}`);
    assert.equal(keptMarker.status, 130, `${keptMarker.stdout}${keptMarker.stderr}`);
    assert.match(keptMarker.stdout, /succeeded, but whether the unit was then active could not be confirmed/);
    assert.ok(!keptMarker.downloaded, "a watch that read the unit active downloaded results");
    assert.ok(!keptMarker.deleted, "a watch that read the unit active deleted the droplet");
    // An ordinary launch, waited on, whose round finishes (its unit then inactive with no job
    // queued and its log all done) is still downloaded and its droplet destroyed.
    const ordinary = launch({ progress: unfinished(other), fake: { FAKE_STARTED: startedFile, FAKE_STARTED_STATE: "inactive", FAKE_START_DONE: remoteLog }, create: true, detach: false, fast: true });
    assert.match(ordinary.stdout, /downloading the results/, `${ordinary.stdout}${ordinary.stderr}`);
    assert.ok(!ordinary.stdout.includes("could not be confirmed"), ordinary.stdout);
    assert.ok(ordinary.started && ordinary.downloaded && ordinary.deleted, ordinary.calls.join("\n---\n").slice(0, 2000));
    const collectWith = (/** @type {Setup} */ setup) => { const { argv, options } = prepare({ log: done, collect: true, ...setup }); return outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 })); };
    // A start that completes between the watch's reads, with the log's "all done" kept from an
    // earlier run: read as a state and then a job queue, it was inactive with nothing queued while
    // the unit was active, and the round was collected and its droplet destroyed. Two snapshots
    // around the log, each its state and job from one query, disagree, so the round is running.
    const flips = join(root, "flips");
    const torn = collectWith({ fake: { FAKE_FLIP: flips } });
    assert.ok(!torn.deleted, "a watch whose reads tore deleted the droplet");
    assert.ok(!torn.downloaded, "a watch whose reads tore downloaded results");
    assert.equal(torn.status, 3, `${torn.stdout}${torn.stderr}`);
    assert.match(torn.stdout, /round r1 is still running/);
    // The unit starts after the watch saw it ended, before the reservation's terminal recheck:
    // refuse before downloading or deleting.
    const lateStart = collectWith({ fake: { FAKE_FLIP: flips, FAKE_FLIP_AT: "3" } });
    assert.ok(!lateStart.deleted, "a unit that started after the watch saw it end had its droplet deleted");
    assert.equal(lateStart.status, 3, `${lateStart.stdout}${lateStart.stderr}`);
    assert.ok(!lateStart.downloaded);
    assert.match(lateStart.stdout, /corten-bench-r1 on the droplet at 203\.0\.113\.9 could not be confirmed ended after taking the collection reservation/);
    assert.match(lateStart.stdout, /verify and retire that exact host separately/);
    // The first custody check finds a start queued for the unit (its job waiting): a refusal, as
    // the clear's is, so the droplet this launch created is not destroyed, nothing is cleared,
    // started or downloaded, and the operator is told how to delete it.
    const firstQueued = (() => {
      const { argv, options } = prepare({ progress: unfinished(other), fake: { FAKE_JOBS: jobsFile }, fast: true, create: true });
      writeFileSync(jobsFile, "4242 corten-bench-r1.service start waiting\n");
      return outcome(spawnSync(process.execPath, argv, { ...options, timeout: 120_000 }));
    })();
    assert.ok(firstQueued.calls.some((c) => c.startsWith("doctl compute droplet create")), "no droplet was created");
    assert.ok(!firstQueued.deleted, "a first check that found a queued start deleted the droplet");
    assert.ok(!firstQueued.downloaded, "a first check that found a queued start downloaded results");
    assert.notEqual(firstQueued.status, 0, firstQueued.stdout);
    assert.match(firstQueued.stderr, /a job for it is queued after its stop \(job 4242\), so it may yet start/);
    assert.equal(firstQueued.progress, unfinished(other));
    notStarted(firstQueued, "start queued at the first check");
    assert.match(firstQueued.stdout, refusal);
    assert.match(firstQueued.stdout, /delete it with doctl compute droplet delete 4242 --force/);
    assert.equal(target(), null);
    await t.test("an unanswered launch watch does not reboot under another controller's custody", () => {
      const r = launch({ progress: unfinished(other), extra: ["--stall", "0.00001"], fake: { FAKE_STARTED: startedFile, FAKE_DROP_WATCH: "1", FAKE_DOCTL_ACCOUNT: "1", FAKE_PEER_WATCH: "peer-watch" }, create: true, detach: false, fast: true });
      assert.ok(r.started, r.units.join("; "));
      assert.equal(target(), "peer-watch");
      assert.equal(r.calls.filter((c) => c.startsWith("doctl compute droplet-action power-cycle")).length, 0, "a detached launch watcher rebooted a host it no longer holds");
      assert.ok(!r.deleted && !r.downloaded);
      assert.notEqual(r.status, 0, r.stdout);
      assert.match(r.stdout, /corten-bench-r1 on the droplet at 203\.0\.113\.9 could not be confirmed ended/);
    });
    // The control: the same, but the unit then reads ended: what the round has is downloaded and
    // the droplet destroyed, as before.
    const lostEnded = launch({ progress: unfinished(other), extra: ["--stall", "0.00001"], fake: { FAKE_STARTED: startedFile, FAKE_STARTED_STATE: "inactive", FAKE_DROP_WATCH: "1", FAKE_DOCTL_ACCOUNT: "1" }, create: true, detach: false, fast: true });
    assert.notEqual(lostEnded.status, 0, lostEnded.stdout);
    assert.match(lostEnded.stdout, /downloading what it has/, `${lostEnded.stdout}${lostEnded.stderr}`);
    assert.ok(lostEnded.downloaded && lostEnded.deleted, lostEnded.calls.join("\n---\n").slice(0, 2000));
    // The same, but a start of the unit runs during the download, after the snapshots that let it
    // begin: the results come down, but the unit no longer reads ended after the download, so the
    // droplet is left (the check after the download), with how to delete it.
    const lostLate = launch({ progress: unfinished(other), extra: ["--stall", "0.00001"], fake: { FAKE_STARTED: startedFile, FAKE_STARTED_STATE: "inactive", FAKE_DROP_WATCH: "1", FAKE_DOCTL_ACCOUNT: "1", FAKE_START_IN_DOWNLOAD: join(root, "download-start") }, create: true, detach: false, fast: true });
    assert.notEqual(lostLate.status, 0, lostLate.stdout);
    assert.match(lostLate.stdout, /reads ended, so downloading what it has/, `${lostLate.stdout}${lostLate.stderr}`);
    assert.ok(lostLate.downloaded, lostLate.calls.join("\n---\n").slice(0, 2000));
    assert.ok(!lostLate.deleted, "a unit that started during the download after the watch gave up had its droplet deleted");
    assert.match(lostLate.stdout, /corten-bench-r1 on the droplet at 203\.0\.113\.9 could not be confirmed ended after the download/);
    assert.match(lostLate.stdout, /verify and retire that exact host separately/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a progress line is written whole before its step starts, or the step is not started and the cut line is read as an unfinished count step", async () => {
  const root = mkdtempSync(join(tmpdir(), "progress-line-"));
  try {
    const file = join(root, "results-r1.progress");
    const append = (/** @type {string} */ line, /** @type {any} */ write) => { const fd = openSync(file, "a+"); try { appendLine(fd, line, write); } finally { closeSync(fd); } };
    // A write that takes 3 bytes at a time: called again for the rest, so the line is whole.
    const calls = [];
    append("t boot");
    append("t start count 0f1e2d3c-4b5a-4968-8776-655443322110", (/** @type {number} */ fd, /** @type {Buffer} */ b, /** @type {number} */ at, /** @type {number} */ n) => (calls.push(n), writeSync(fd, b, at, Math.min(3, n))));
    assert.equal(readFileSync(file, "utf8"), "t boot\nt start count 0f1e2d3c-4b5a-4968-8776-655443322110\n");
    assert.ok(calls.length > 1, String(calls.length));
    // A write that stops part way (writes none, or fails): the line is cut short and appendLine throws.
    for (const stop of ["none", "ENOSPC"]) {
      writeFileSync(file, "t boot\nt start fixture\nt end fixture\n");
      let n = 0;
      const short = (/** @type {number} */ fd, /** @type {Buffer} */ b, /** @type {number} */ at, /** @type {number} */ len) => {
        if (n++ === 0) return writeSync(fd, b, at, 10);
        if (stop === "none") return 0;
        throw Object.assign(new Error("ENOSPC: no space left on device, write"), { code: "ENOSPC" });
      };
      assert.throws(() => append("2026-11-26T10:00:00.000Z start count 0f1e2d3c-4b5a-4968-8776-655443322110", short), stop === "none" ? /was cut short: 10 of its 74 bytes were written/ : /ENOSPC/, stop);
      const text = readFileSync(file, "utf8");
      assert.equal(text, "t boot\nt start fixture\nt end fixture\n2026-11-26", stop);
      // A start again reads it as a count step that did not end.
      assert.match(countRestartError(text, "0f1e2d3c-4b5a-4968-8776-655443322110") ?? "", /ends in a line cut short/, stop);
      // The next line is written on a line of its own, so the round's failure is read as one.
      append("t failed");
      assert.equal(readFileSync(file, "utf8"), "t boot\nt start fixture\nt end fixture\n2026-11-26\nt failed\n", stop);
      assert.equal(resumeAt(readFileSync(file, "utf8"), "count").ended, "failed", stop);
    }
    // A step whose start was not written is not started.
    const log = [];
    await assert.rejects(runSteps(["count", "conform"], [["count", 60, "count.mjs", "r1"], ["conform", 60, "conform.mjs", "r1"]], {
      call: async (_, args) => { log.push(`call ${args[0]}`); return { stopped: null, code: 0 }; },
      progress: (what) => { log.push(`progress ${what}`); if (what === "start count") throw new Error("the progress line was cut short"); },
      skip: () => {}, reset: () => {}, build: async () => {}, open: async () => null, close: () => {}, linux: true, clock: () => 0, summary: ["summarize.mjs", "r1"], done: () => {},
    }), /cut short/);
    assert.deepEqual(log, ["progress start count"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("an unattended run-all.mjs whose count step's start is written short writes the rest before it counts, and one whose write fails does not count and records the round failed", { skip: process.platform !== "linux" && "an unattended round runs on Linux only" }, async () => {
  const bench = resolve(import.meta.dirname, "..");
  const root = mkdtempSync(join(tmpdir(), "run-all-short-"));
  const boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
  try {
    for (const mode of ["short", "enospc"]) {
      const copy = join(root, mode, "bench");
      for (const file of importClosure(join(import.meta.dirname, "run-all.mjs"))) {
        mkdirSync(dirname(join(copy, relative(bench, file))), { recursive: true });
        copyFileSync(file, join(copy, relative(bench, file)));
      }
      const here = join(copy, "fullstack");
      const stand = (/** @type {string} */ script) => writeFileSync(join(here, script), `import { appendFileSync } from "node:fs";\nappendFileSync(${JSON.stringify(join(here, "ran.txt"))}, ${JSON.stringify(script)} + "\\n");\nprocess.exit(0);\n`);
      for (const script of ["count.mjs", "conform.mjs", "summarize.mjs"]) stand(script);
      fakeCountOutput(here);
      // fs.writeSync as the kernel may answer it: the count step's start line takes only 10 bytes,
      // and the next write after it takes the rest ("short") or fails ("enospc").
      const patch = join(root, mode, "short-write.mjs");
      writeFileSync(patch, `import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
const real = fs.writeSync;
let cut = null;
fs.writeSync = function (fd, data, offset, length, position) {
  const buf = typeof data === "string" ? Buffer.from(data) : Buffer.from(data.buffer, data.byteOffset, data.byteLength);
  const from = typeof data === "string" ? 0 : offset ?? 0;
  const len = typeof data === "string" ? buf.length : length ?? buf.length - from;
  if (cut === null && buf.subarray(from, from + len).toString().includes("start count")) { cut = fd; return real.call(this, fd, buf, from, 10); }
  if (cut === fd) { cut = -1; if (${JSON.stringify(mode)} === "enospc") throw Object.assign(new Error("ENOSPC: no space left on device, write"), { code: "ENOSPC" }); }
  return real.call(this, fd, data, offset, length, position);
};
syncBuiltinESMExports();
`);
      const scratch = join(root, mode, "tmp");
      mkdirSync(scratch);
      const child = spawn(process.execPath, ["--import", pathToFileURL(patch).href, join(here, "run-all.mjs"), "r1", "10", "count", "conform", "--unattended"], {
        cwd: here, env: { PATH: dirname(process.execPath), HOME: scratch, TMPDIR: scratch, BENCH_APP_CPUS: "1", BENCH_APPS: "corten" }, stdio: ["ignore", "pipe", "pipe"],
      });
      let said = "";
      for (const stream of [child.stdout, child.stderr]) stream.on("data", (d) => (said += d));
      const exit = await new Promise((done) => child.on("close", done));
      const ran = existsSync(join(here, "ran.txt")) ? readFileSync(join(here, "ran.txt"), "utf8").split("\n").filter(Boolean) : [];
      const text = readFileSync(join(here, "results-r1.progress"), "utf8");
      const lines = text.split("\n").filter(Boolean);
      if (mode === "short") {
        assert.equal(exit, 0, said);
        // The start line is whole, on its own line, and names this boot.
        assert.equal(lines[1].split(" ").slice(1).join(" "), `start count ${boot}`, text);
        assert.deepEqual(lines.map(stepEvent), ["boot", "start count", "end count", "start conform", "end conform", "start summary", "finished"], text);
        assert.deepEqual(ran, ["count.mjs", "conform.mjs", "summarize.mjs"], said);
      } else {
        assert.equal(exit, 1, said);
        assert.deepEqual(ran, [], `count dispatched after its start line was cut short: ${said}`);
        assert.match(said, /round failed: .*ENOSPC/, said);
        // The cut line stays as it is, and the failure is read on its own line: the round does not start again.
        assert.equal(lines.length, 3, text);
        assert.equal(lines[1].length, 10, text);
        assert.equal(lines[2].split(" ").slice(1).join(" "), "failed", text);
        assert.equal(resumeAt(text, "count").ended, "failed", text);
      }
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

/** The relative module files `entry` imports, itself included, followed through every file they import. */
function importClosure(/** @type {string} */ entry) {
  const seen = new Set();
  const visit = (/** @type {string} */ file) => {
    if (seen.has(file)) return;
    seen.add(file);
    for (const [, spec] of readFileSync(file, "utf8").matchAll(/^\s*import\s+(?:[^"']*?\s+from\s+)?["'](\.{1,2}\/[^"']+)["']/gm)) visit(resolve(dirname(file), spec));
  };
  visit(entry);
  return [...seen];
}

test("standalone build rounds refuse to mix source commits or build budgets", () => {
  const root = mkdtempSync(join(tmpdir(), "build-round-"));
  try {
    const checkout = resolve(import.meta.dirname, "../..");
    const extract = join(root, "extracted");
    const source = join(import.meta.dirname, "build.mjs");
    for (const file of [...importClosure(source),
      join(import.meta.dirname, "apps/fastapi/templates/item.html"),
      join(import.meta.dirname, "apps/fastapi/.dockerignore"),
      join(import.meta.dirname, "apps/gin/Dockerfile"),
      join(import.meta.dirname, "apps/gin/views.templ"),
      join(checkout, "examples/card-market/src/views/alert.rs"),
      join(import.meta.dirname, "apps/express/views/item.ejs")]) {
      const copy = join(root, relative(checkout, file));
      mkdirSync(dirname(copy), { recursive: true });
      copyFileSync(file, copy);
    }
    const gitEnv = fixtureGitEnv();
    const git = (/** @type {string[]} */ args) => {
      const r = spawnSync("git", args, { cwd: root, env: gitEnv, encoding: "utf8", timeout: 10_000 });
      assert.equal(r.status, 0, r.stderr);
    };
    git(["init", "-q"]);
    git(["add", "."]);
    const commit = ["-c", "user.name=Build fixture", "-c", "user.email=build@example.invalid",
      "-c", "commit.gpgsign=false", "commit", "-qm"];
    git([...commit, "initial inputs"]);
    // These are deliberately not versioned and must not change the archived Docker inputs.
    writeFileSync(join(root, ".git/info/attributes"), "bench/fullstack/apps/fastapi/.dockerignore export-ignore\n");
    const globalAttributes = join(root, "global-attributes");
    const globalConfig = join(root, "global-config");
    writeFileSync(globalAttributes, "bench/fullstack/apps/gin/Dockerfile export-ignore\n");
    git(["config", "--file", globalConfig, "core.attributesFile", globalAttributes]);
    // Load the real CLI, with only Docker replaced: nothing can build or remove a real image.
    const fakeDocker = "data:text/javascript;base64," + Buffer.from(`
      import { appendFileSync, existsSync } from "node:fs";
      import { dirname, join } from "node:path";
      import { spawn, spawnSync } from "node:child_process";
      import { mock } from "node:test";
      mock.module("node:child_process", { exports: { spawn, spawnSync(command, args, options) {
        if (command === "tar" && Object.keys(options.env).some(key => key.toUpperCase() === "TAR_OPTIONS")) {
          throw new Error("Extraction inherited TAR_OPTIONS");
        }
        if (command === "tar" && process.env.BUILD_TAR_FAIL) {
          appendFileSync(process.env.BUILD_TRACE, "tar scratch: " + dirname(args.at(-1)) + "\\n");
          return { status: 2, stdout: "", stderr: "fixture extraction failure" };
        }
        if (command !== "docker") return spawnSync(command, args, options);
        appendFileSync(process.env.BUILD_TRACE, args[0] + "\\n");
        if (args[0] === "build" && args.includes("bb-fastapi:src")) {
          const context = args.at(-1);
          appendFileSync(process.env.BUILD_TRACE, "fastapi context: tracked=" + existsSync(join(context, "templates/item.html")) +
            " untracked=" + existsSync(join(context, "templates/untracked-note.txt")) +
            " ignore=" + existsSync(join(context, ".dockerignore")) + "\\n");
        }
        if (args[0] === "build" && args.includes("bb-corten:src")) {
          const context = args.at(-1);
          appendFileSync(process.env.BUILD_TRACE, "root context: " + existsSync(join(context, "examples/card-market/src/views/alert.rs")) +
            " local git: " + existsSync(join(context, ".git")) + "\\n");
        }
        if (args[0] === "build" && args.includes("--target") && args.includes("bb-tools-gin")) {
          const context = args.at(-1);
          appendFileSync(process.env.BUILD_TRACE, "tools stage: Dockerfile=" + existsSync(join(context, "Dockerfile")) +
            " untracked=" + existsSync(join(context, "untracked-tool-note.txt")) + "\\n");
        }
        const info = { "{{.NCPU}}": "8", "{{.MemTotal}}": "17179869184", "{{.Driver}}": "overlayfs" };
        const stdout = args[0] === "info" ? info[args[2]] :
          args[0] === "start" ? "BENCH ms 100\\nBENCH cpuUsec 100000\\nBENCH anonPeakBytes 1048576\\n" :
          args[0] === "container" ? "1024" : "";
        if (stdout === undefined) throw new Error("Unexpected Docker info probe");
        return { status: 0, stdout, stderr: "" };
      } } });
    `).toString("base64");
    const trace = join(root, "calls.txt");
    const result = join(root, "bench/fullstack/results/local-test/build.json");
    const run = (/** @type {string} */ app, /** @type {string} */ cores = "0-3", directory = root, failTar = false) => {
      writeFileSync(trace, "");
      return spawnSync(process.execPath, ["--experimental-test-module-mocks", "--import", fakeDocker,
        join(directory, relative(checkout, source)), "local-test", app, "2"], {
        cwd: directory, encoding: "utf8", timeout: 15_000,
        env: { ...gitEnv, GIT_CONFIG_GLOBAL: globalConfig, GIT_ATTR_SOURCE: "HEAD",
          BENCH_TIER: "defaults", BENCH_EDGE: "", BENCH_APPS: "corten,fastapi,express",
          BENCH_BUILD_CPUS: cores, BENCH_BUILD_SCALE: "", BENCH_DOCKER_REBUILD_APPS: "", BUILD_TRACE: trace,
          TAR_OPTIONS: "--exclude=item.html", BUILD_TAR_FAIL: failTar ? "1" : "" },
      });
    };
    writeFileSync(join(root, "bench/fullstack/apps/fastapi/templates/untracked-note.txt"), "local notes\n");
    writeFileSync(join(root, "bench/fullstack/apps/gin/untracked-tool-note.txt"), "local stage notes\n");
    const first = run("fastapi");
    assert.equal(first.status, 0, first.stderr);
    assert.match(readFileSync(trace, "utf8"), /fastapi context: tracked=true untracked=false ignore=true/);
    assert.equal(JSON.parse(readFileSync(result, "utf8")).fastapi.complete, true);
    assert.equal(JSON.parse(readFileSync(result, "utf8")).fastapi.inputs.contextSource, "git-archive/v1");
    const initial = readFileSync(result, "utf8");
    const incompatible = (/** @type {ReturnType<typeof run>} */ r) => {
      assert.equal(r.status, 1, r.stderr);
      assert.match(r.stderr, /different build inputs; use a new round name/);
      assert.doesNotMatch(readFileSync(trace, "utf8"), /\b(?:rmi|build|create|start)\b/);
    };
    incompatible(run("express", "2-5"));
    assert.equal(readFileSync(result, "utf8"), initial);
    const prior = JSON.parse(initial);
    delete prior.fastapi.inputs.contextSource;
    writeFileSync(result, JSON.stringify(prior));
    incompatible(run("express"));
    assert.equal(readFileSync(result, "utf8"), JSON.stringify(prior));
    writeFileSync(result, initial);
    const missingContext = run("drogon");
    assert.equal(missingContext.status, 1, missingContext.stderr);
    assert.match(missingContext.stderr, /Could not read the build checkout/);
    assert.doesNotMatch(readFileSync(trace, "utf8"), /\b(?:rmi|build|create|start)\b/);
    assert.equal(readFileSync(result, "utf8"), initial);
    const extractFailure = run("express", "0-3", root, true);
    assert.equal(extractFailure.status, 1, extractFailure.stderr);
    assert.match(extractFailure.stderr, /Could not extract the committed build contexts/);
    const extractTrace = readFileSync(trace, "utf8");
    assert.doesNotMatch(extractTrace, /^(?:rmi|build|create|start)$/m);
    const failedScratch = /^tar scratch: (.+)$/m.exec(extractTrace)?.[1];
    assert.ok(failedScratch && !existsSync(failedScratch), "failed extraction must remove its scratch directory");
    assert.equal(readFileSync(result, "utf8"), initial);
    const staged = run("corten,gin");
    assert.equal(staged.status, 0, staged.stderr);
    assert.match(readFileSync(trace, "utf8"), /root context: true local git: false/);
    assert.match(readFileSync(trace, "utf8"), /tools stage: Dockerfile=true untracked=false/);
    writeFileSync(result, initial);
    const compatible = run("express");
    assert.equal(compatible.status, 0, compatible.stderr);
    const together = readFileSync(result, "utf8");
    assert.deepEqual(Object.keys(JSON.parse(together)), ["fastapi", "express"]);
    git([...commit, "other checkout", "--allow-empty"]);
    incompatible(run("fastapi"));
    assert.equal(readFileSync(result, "utf8"), together);
    const legacy = JSON.stringify({ fastapi: { complete: true } });
    writeFileSync(result, legacy);
    incompatible(run("express"));
    assert.equal(readFileSync(result, "utf8"), legacy);
    writeFileSync(result, "{");
    const malformed = run("express");
    assert.equal(malformed.status, 1, malformed.stderr);
    assert.match(malformed.stderr, /saved build results cannot be read/);
    assert.equal(readFileSync(result, "utf8"), "{");
    const view = "bench/fullstack/apps/express/views/item.ejs";
    const input = join(root, view);
    const clean = readFileSync(input);
    writeFileSync(input, Buffer.concat([clean, Buffer.from("\n")]));
    const dirty = run("express");
    assert.equal(dirty.status, 1, dirty.stderr);
    assert.match(dirty.stderr, /checkout without tracked changes/);
    assert.equal(readFileSync(trace, "utf8"), "");
    // An extracted launcher tree need not contain Git metadata, even under another checkout.
    for (const file of [...importClosure(source).map((f) => relative(checkout, f)), view,
      "bench/fullstack/apps/fastapi/templates/item.html"]) {
      const dest = join(extract, file);
      mkdirSync(dirname(dest), { recursive: true });
      copyFileSync(join(checkout, file), dest);
    }
    const archiveRun = run("express", "0-3", extract);
    assert.equal(archiveRun.status, 0, archiveRun.stderr);
    const archiveResult = join(extract, relative(root, result));
    const unbound = readFileSync(archiveResult, "utf8");
    assert.equal(JSON.parse(unbound).express.inputs.commit, null);
    assert.equal(Object.hasOwn(JSON.parse(unbound).express.inputs, "contextSource"), false);
    const unboundResume = run("fastapi", "0-3", extract);
    assert.equal(unboundResume.status, 1, unboundResume.stderr);
    assert.match(unboundResume.stderr, /no source identity/);
    assert.equal(readFileSync(archiveResult, "utf8"), unbound);

    const stamp = join(extract, "bench/fullstack/.build-source");
    writeFileSync(archiveResult, "{}");
    writeFileSync(stamp, "a".repeat(64) + "\n");
    const firstApp = run("fastapi", "0-3", extract);
    assert.equal(firstApp.status, 0, firstApp.stderr);
    const nextApp = run("express", "0-3", extract);
    assert.equal(nextApp.status, 0, nextApp.stderr);
    const bound = readFileSync(archiveResult, "utf8");
    assert.equal(JSON.parse(bound).express.inputs.uploadSha256, "a".repeat(64));
    writeFileSync(stamp, "b".repeat(64) + "\n");
    incompatible(run("express", "0-3", extract));
    assert.equal(readFileSync(archiveResult, "utf8"), bound);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

const stepEvent = (/** @type {string} */ line) => {
  const [, step = "", what] = line.split(" ");
  return step === "boot" || step === "finished" || !what ? step : `${step} ${what}`;
};
const countRows = (/** @type {number} */ n) => Array.from({ length: 3 }, () => ({
  userPerRequest: n, kernelPerRequest: n, failed: 0, requests: 5000, kernelPass: { failed: 0, requests: 5000 },
}));
function fakeCountOutput(/** @type {string} */ here) {
  const file = join(here, "count.mjs");
  const stand = readFileSync(file, "utf8");
  writeFileSync(file, 'import { writeFileSync } from "node:fs";\n'
    + stand.replace("process.exit(0);", `writeFileSync(process.argv.at(-1).slice("--count-output=".length), ${JSON.stringify(JSON.stringify({ "corten/page": countRows(1000), "corten/json": countRows(1000) }))});\nprocess.exit(0);`));
}

test("summary rebuild and trend never use unadmitted counts, while legacy offline reading is unchanged", () => {
  const root = mkdtempSync(join(tmpdir(), "count-replay-"));
  try {
    const source = join(import.meta.dirname, "summarize.mjs");
    const bench = resolve(import.meta.dirname, "..");
    for (const file of importClosure(source)) {
      const copy = join(root, relative(bench, file));
      mkdirSync(dirname(copy), { recursive: true });
      copyFileSync(file, copy);
    }
    const results = join(root, "fullstack", "results");
    const round = "r1";
    const dir = join(results, round);
    mkdirSync(dir, { recursive: true });
    const commit = spawnSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" });
    assert.equal(commit.status, 0, commit.stderr);
    writeFileSync(join(dir, "commit.txt"), commit.stdout);
    const old = JSON.stringify({ "corten/json": countRows(123456) });
    writeFileSync(join(dir, "instructions.json"), old);
    const other = { corten: { failed: "unrelated build evidence" } };
    writeFileSync(join(dir, "build.json"), JSON.stringify(other));
    const rebuild = () => {
      const r = spawnSync(process.execPath, [join(root, relative(bench, source)), round], { encoding: "utf8", timeout: 15_000, env: { ...process.env, BENCH_TIER: "defaults", BENCH_APPS: "corten" } });
      assert.equal(r.status, 0, r.stderr);
      const summary = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
      assert.deepEqual(summary.build, other);
      return summary;
    };
    const trendSummary = () => roundsIn(results)[0].summary;
    const trend = () => trendSummary().instructions;
    const legacy = rebuild();
    assert.ok(!Object.hasOwn(legacy, "countAdmission"));
    assert.equal(legacy.instructions["corten/json"].user, 123456);
    assert.deepEqual(trend(), legacy.instructions);
    const id = beginCount(dir);
    assert.deepEqual(trend(), {}, "still on the old summary, before rebuilding");
    assert.deepEqual(rebuild().instructions, {});
    assert.equal(checkCountCollection(dir, id)?.rows, null, "an empty instruction section is a valid managed non-count outcome");
    assert.equal(readFileSync(join(dir, "instructions.json"), "utf8"), old);
    const file = join(root, "fresh.json");
    const rows = { "corten/json": [3000, 400, 1000].map((n) => countRows(n)[0]), "corten/page": { failed: "no container" } };
    writeFileSync(file, JSON.stringify(rows));
    assert.throws(() => admitCount(dir, id, file, ["corten/json"], 3), /each requested target/);
    assert.deepEqual(trend(), {});
    admitCount(dir, id, file, ["corten/json", "corten/page"], 3);
    const fresh = rebuild();
    assert.deepEqual(fresh.instructions, {
      "corten/json": { user: 1000, kernel: 1000, kernelLoad: "second", runs: 3, failed: 0 },
      "corten/page": { failed: "no container" },
    });
    assert.deepEqual(checkCountCollection(dir, id)?.rows, rows);
    assert.deepEqual(trend(), fresh.instructions);
    const summaryPath = join(dir, "summary.json");
    const saved = { ...fresh, instructions: { ...fresh.instructions, "corten/json": { ...fresh.instructions["corten/json"], user: 123456 } } };
    writeFileSync(summaryPath, JSON.stringify(saved));
    assert.equal(saved.countAdmission, countIdentity(readCount(dir)));
    assert.deepEqual(readCount(dir)?.rows, rows, "only the saved summary changed");
    assert.equal(checkCountCollection(dir, id), null);
    assert.deepEqual(trend(), {});
    assert.deepEqual(trendSummary().build, other);
    assert.equal(JSON.parse(readFileSync(summaryPath, "utf8")).instructions["corten/json"].user, 123456, "trend does not rewrite evidence");
    assert.deepEqual(rebuild().instructions, fresh.instructions);
    assert.deepEqual(checkCountCollection(dir, id)?.rows, rows);
    assert.deepEqual(trend(), fresh.instructions);
    writeFileSync(join(dir, "instructions.json"), old);
    assert.deepEqual(trend(), {}, "a standalone write cannot certify itself for the managed round");
    rmSync(join(dir, "count-admission.json"));
    assert.deepEqual(rebuild().instructions, {}, "a managed summary cannot fall back to legacy after a receipt is lost");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("an unattended count must settle successfully and write fresh rows before any later step", { skip: process.platform !== "linux" && "an unattended round runs on Linux only" }, async () => {
  const bench = resolve(import.meta.dirname, "..");
  const root = mkdtempSync(join(tmpdir(), "run-all-halt-"));
  try {
    for (const code of [4, 0, 1]) {
      const copy = join(root, String(code), "bench");
      for (const file of importClosure(join(import.meta.dirname, "run-all.mjs"))) {
        mkdirSync(dirname(join(copy, relative(bench, file))), { recursive: true });
        copyFileSync(file, join(copy, relative(bench, file)));
      }
      const here = join(copy, "fullstack");
      // Stand-ins for the step's scripts: each records that it ran; count.mjs exits with the code under test.
      const stand = (/** @type {string} */ name, /** @type {string} */ exit) => writeFileSync(join(here, name), `import { appendFileSync } from "node:fs";\nappendFileSync(${JSON.stringify(join(here, "ran.txt"))}, ${JSON.stringify(name)} + "\\n");\nprocess.exit(${exit});\n`);
      stand("count.mjs", String(code));
      if (code === 0) fakeCountOutput(here);
      stand("conform.mjs", "0");
      stand("summarize.mjs", "0");
      const result = join(here, "results", "r1");
      mkdirSync(result, { recursive: true });
      const sentinel = JSON.stringify({ "corten/json": countRows(123456) });
      writeFileSync(join(result, "instructions.json"), sentinel);
      writeFileSync(join(result, "build.json"), "{}");
      const scratch = join(root, String(code), "tmp");
      mkdirSync(scratch);
      // No docker on PATH: the clean slate's docker calls fail and change nothing.
      const child = spawn(process.execPath, [join(here, "run-all.mjs"), "r1", "10", "count", "conform", "--unattended"], {
        cwd: here, env: { PATH: dirname(process.execPath), HOME: scratch, TMPDIR: scratch, BENCH_APP_CPUS: "1", BENCH_APPS: "corten" }, stdio: ["ignore", "pipe", "pipe"],
      });
      let said = "";
      for (const stream of [child.stdout, child.stderr]) stream.on("data", (d) => (said += d));
      const exit = await new Promise((done) => child.on("close", done));
      const ran = readFileSync(join(here, "ran.txt"), "utf8").split("\n").filter(Boolean);
      const lines = readFileSync(join(here, "results-r1.progress"), "utf8").split("\n").filter(Boolean);
      const progress = lines.map(stepEvent);
      // The count step's start names the boot it started in.
      assert.equal(lines.find((l) => l.split(" ")[1] === "start")?.split(" ").slice(1).join(" "), `start count ${readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim()}`);
      if (code !== 0) {
        assert.equal(exit, 1, said);
        assert.deepEqual(ran, ["count.mjs"], said);
        assert.deepEqual(progress, ["boot", "start count", "failed"], said);
        if (code === 4) assert.match(readFileSync(join(result, "skipped.txt"), "utf8"), /step count skipped: count\.mjs exited 4: a perf it started was not seen to end, so the round stops here/);
        else assert.match(said, /count\.mjs exited with 1; the round stopped in its count step/);
        assert.ok(!said.includes("all done"), said);
        assert.equal(readCount(result)?.rows, null);
        assert.equal(readFileSync(join(result, "instructions.json"), "utf8"), sentinel);
        assert.equal(readFileSync(join(result, "build.json"), "utf8"), "{}");
      } else {
        assert.equal(exit, 0, said);
        assert.deepEqual(ran, ["count.mjs", "conform.mjs", "summarize.mjs"], said);
        assert.deepEqual(progress, ["boot", "start count", "end count", "start conform", "end conform", "start summary", "finished"], said);
        assert.ok(!existsSync(join(here, "results", "r1", "skipped.txt")), said);
        assert.equal(countFinish(lines.at(-1)), readCount(result)?.id);
        assert.equal(readCount(result)?.rows["corten/json"][0].userPerRequest, 1000);
      }
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("an unattended run-all.mjs that starts again in the boot its count step started in ends the round; one in another boot goes on", { skip: process.platform !== "linux" && "an unattended round runs on Linux only" }, async () => {
  const bench = resolve(import.meta.dirname, "..");
  const root = mkdtempSync(join(tmpdir(), "run-all-restart-"));
  const boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
  try {
    const otherBoot = boot === "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee" ? "bbbbbbbb-bbbb-4ccc-8ddd-eeeeeeeeeeee" : "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    for (const [name, at] of [["same", boot], ["legacy", ""], ["other", otherBoot], ["other-mismatched", otherBoot], ["cut", null], ["peer", otherBoot]]) {
      const copy = join(root, name, "bench");
      for (const file of importClosure(join(import.meta.dirname, "run-all.mjs"))) {
        mkdirSync(dirname(join(copy, relative(bench, file))), { recursive: true });
        copyFileSync(file, join(copy, relative(bench, file)));
      }
      const here = join(copy, "fullstack");
      const stand = (/** @type {string} */ script) => writeFileSync(join(here, script), `import { appendFileSync } from "node:fs";\nappendFileSync(${JSON.stringify(join(here, "ran.txt"))}, ${JSON.stringify(script)} + "\\n");\nprocess.exit(0);\n`);
      for (const script of ["count.mjs", "conform.mjs", "summarize.mjs"]) stand(script);
      // A start before this one, which stopped in its count step: run-all.mjs killed, or the host restarted.
      // "cut": a start line written short, with no end, as a write before appendLine could leave it.
      const result = join(here, "results", "r1");
      const id = beginCount(result);
      const sentinel = JSON.stringify({ "corten/json": countRows(123456) });
      if (name === "other-mismatched") {
        const output = join(here, "old.json");
        writeFileSync(output, sentinel);
        admitCount(result, id, output, ["corten/json"], 3);
      } else writeFileSync(join(result, "instructions.json"), sentinel);
      const original = name === "other" ? ` ${id}` : name === "other-mismatched" ? ` ${"0".repeat(32)}` : "";
      writeFileSync(join(here, "results-r1.progress"), at === null ? "t boot\nt start co"
        : `t boot${original}\nt ${`start count ${at}`.trimEnd()}\n`);
      const peer = join(here, "results-r2.progress"), current = join(here, "results-r1.progress");
      const journal = readFileSync(current, "utf8"), stillCounting = `t boot\nt start count ${boot}\n`;
      if (name === "peer") writeFileSync(peer, stillCounting);
      const scratch = join(root, name, "tmp");
      mkdirSync(scratch);
      const child = spawn(process.execPath, [join(here, "run-all.mjs"), "r1", "10", "count", "conform", "--unattended"], {
        cwd: here, env: { PATH: dirname(process.execPath), HOME: scratch, TMPDIR: scratch, BENCH_APP_CPUS: "1" }, stdio: ["ignore", "pipe", "pipe"],
      });
      let said = "";
      for (const stream of [child.stdout, child.stderr]) stream.on("data", (d) => (said += d));
      const exit = await new Promise((done) => child.on("close", done));
      const ran = existsSync(join(here, "ran.txt")) ? readFileSync(join(here, "ran.txt"), "utf8").split("\n").filter(Boolean) : [];
      if (name === "peer") {
        assert.equal(exit, 1, said);
        assert.match(said, /round failed: results-r2\.progress:.*started again in the boot/);
        assert.deepEqual(ran, []);
        assert.equal(readFileSync(current, "utf8"), journal);
        assert.equal(readFileSync(peer, "utf8"), stillCounting);
        assert.ok(!existsSync(join(result, "skipped.txt")));
        assert.equal(readCount(result)?.id, id);
        continue;
      }
      const lines = readFileSync(join(here, "results-r1.progress"), "utf8").split("\n").filter(Boolean);
      const progress = lines.map(stepEvent);
      const skipped = readFileSync(join(here, "results", "r1", "skipped.txt"), "utf8");
      if (name.startsWith("other")) {
        assert.equal(exit, 0, said);
        assert.deepEqual(ran, ["conform.mjs", "summarize.mjs"], said);
        assert.deepEqual(progress, ["boot", "start count", "boot", "start conform", "end conform", "start summary", "finished"], said);
        assert.match(skipped, /step count skipped: the droplet restarted while it ran/);
        const finish = countFinish(lines.at(-1));
        assert.equal(finish, readCount(result)?.id);
        assert.equal(finish === id, name === "other");
        assert.equal(readCount(result)?.rows, null);
        assert.equal(readFileSync(join(result, "instructions.json"), "utf8"), sentinel);
      } else {
        assert.equal(exit, 1, `${name}: ${said}`);
        assert.deepEqual(ran, [], `${name}: ${said}`);
        // Refused before anything is written: a cut file is left as it is, the others record the failure.
        assert.deepEqual(progress, name === "cut" ? ["boot", "start co"] : ["boot", "start count", "failed"], `${name}: ${said}`);
        assert.match(skipped, name === "same" ? /step count skipped: the round stopped in its count step and it started again in the boot its count step started in, so a perf or probe that step started may still run; nothing more runs on this host/
          : name === "cut" ? /step count skipped: the round's progress file ends in a line cut short, so whether its count step started is not known/ : /its count step's start recorded no boot ID/, name);
      }
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

/** A child process as superviseCall reads it, with outputs that never close unless told to. */
function fakeChild() {
  const stream = () => Object.assign(new EventEmitter(), { destroyed: false, destroy() { this.destroyed = true; } });
  return Object.assign(new EventEmitter(), { pid: 4242, exitCode: /** @type {number | null} */ (null), signalCode: null, unrefs: 0, unref() { this.unrefs += 1; }, stdout: stream(), stderr: stream() });
}
const wait = (/** @type {number} */ ms) => new Promise((r) => setTimeout(r, ms));

test("a call settles on its process's exit and releases an output something it started holds open, never as a clean success", async () => {
  // Exit 4 with the output held open: settled with the code and a reason, the outputs destroyed, nothing signalled.
  const held = fakeChild();
  /** @type {string[]} */
  const signals = [];
  const heldRun = superviseCall(/** @type {any} */ (held), { label: "count.mjs", limitMs: Infinity, idleMs: Infinity, signalGroup: (_, s) => signals.push(s), write: () => {}, releaseMs: 100 });
  held.exitCode = 4; held.emit("exit", 4, null);
  const first = await Promise.race([heldRun, wait(5000).then(() => "pending")]);
  assert.notEqual(first, "pending", "a call whose output stays open after its exit never settled");
  assert.equal(/** @type {any} */ (first).code, 4);
  assert.match(/** @type {any} */ (first).stopped, /^count\.mjs exited 4 but its output stayed open 0 s after, so it was released$/);
  assert.ok(held.stdout.destroyed && held.stderr.destroyed);
  assert.equal(countHalt(/** @type {any} */ (first)), "count.mjs exited 4: a perf it started was not seen to end");
  // An exit 0 with its output released is not a clean success either.
  const zero = fakeChild();
  const zeroRun = superviseCall(/** @type {any} */ (zero), { label: "conform.mjs", limitMs: Infinity, idleMs: Infinity, signalGroup: (_, s) => signals.push(s), write: () => {}, releaseMs: 50 });
  zero.exitCode = 0; zero.emit("exit", 0, null);
  assert.match((await zeroRun).stopped ?? "", /exited 0 but its output stayed open/);
  // The control: an exit whose output closes settles clean, with what it wrote passed on.
  const clean = fakeChild();
  /** @type {string[]} */
  const wrote = [];
  const cleanRun = superviseCall(/** @type {any} */ (clean), { label: "conform.mjs", limitMs: Infinity, idleMs: Infinity, signalGroup: (_, s) => signals.push(s), write: (c) => wrote.push(String(c)), releaseMs: 5000 });
  clean.stdout.emit("data", Buffer.from("ok"));
  clean.exitCode = 0; clean.emit("exit", 0, null); clean.emit("close", 0, null);
  assert.deepEqual(await cleanRun, { stopped: null, code: 0, live: false });
  assert.deepEqual(wrote, ["ok"]);
  assert.deepEqual(signals, []);
});

test("a stopped call's group is signalled only while its process is unreaped, and one that never exits is left and released at a bound", async () => {
  // Stopped: SIGTERM; its process exits 4 before the grace, so no SIGKILL goes to the group's number afterwards.
  const exits = fakeChild();
  /** @type {string[]} */
  const signals = [];
  const run = superviseCall(/** @type {any} */ (exits), {
    label: "count.mjs", limitMs: 0, idleMs: Infinity, tickMs: 20, graceMs: 200, releaseMs: 50, write: () => {},
    signalGroup: (pid, s) => { signals.push(`${s} ${pid}`); setImmediate(() => { exits.exitCode = 4; exits.emit("exit", 4, null); }); },
  });
  const result = await run;
  assert.equal(result.code, 4);
  assert.match(result.stopped ?? "", /^count\.mjs ran longer than 0 minutes, so it was stopped; count\.mjs exited 4 but its output stayed open/);
  await wait(400);
  assert.deepEqual(signals, ["SIGTERM 4242"], "a group was signalled after its leader was reaped");
  // Reaped (its exit fields set) before its exit event is delivered: past its limit, nothing is signalled.
  const reaped = fakeChild();
  /** @type {string[]} */
  const none = [];
  reaped.exitCode = 0;
  const reapedRun = superviseCall(/** @type {any} */ (reaped), { label: "look.mjs", limitMs: 0, idleMs: 0, tickMs: 10, graceMs: 20, releaseMs: 1000, write: () => {}, signalGroup: (_, s) => none.push(s) });
  await wait(100);
  reaped.emit("exit", 0, null); reaped.emit("close", 0, null);
  assert.deepEqual(await reapedRun, { stopped: null, code: 0, live: false });
  assert.deepEqual(none, []);
  // Never exits: SIGTERM, then SIGKILL while still unreaped, then left unreferenced with its output released.
  const stuck = fakeChild();
  /** @type {string[]} */
  const both = [];
  const stuckResult = await superviseCall(/** @type {any} */ (stuck), { label: "count.mjs", limitMs: 0, idleMs: Infinity, tickMs: 20, graceMs: 50, releaseMs: 50, write: () => {}, signalGroup: (_, s) => both.push(s) });
  assert.deepEqual(both, ["SIGTERM", "SIGKILL"]);
  assert.equal(stuckResult.code, null);
  assert.match(stuckResult.stopped ?? "", /count\.mjs was still running 0 s after it was stopped, so it was left and its output released/);
  assert.ok(stuck.stdout.destroyed && stuck.stderr.destroyed && stuck.unrefs === 1);
  assert.equal(stuckResult.live, true);
  assert.notEqual(countHalt(stuckResult), null);
});

test("a real call that could not be started settles with why, never as an exit, though Node has set its exit code", async () => {
  const child = spawn(join(tmpdir(), "corten-no-such-command-i2151"), [], { stdio: ["ignore", "pipe", "pipe"], detached: process.platform !== "win32" });
  /** @type {string[]} */
  const signals = [];
  const result = await superviseCall(child, { label: "count.mjs", limitMs: Infinity, idleMs: Infinity, signalGroup: (_, s) => signals.push(s), write: () => {}, releaseMs: 500 });
  assert.equal(child.pid, undefined);
  assert.equal(result.code, null);
  assert.equal(result.live, false);
  assert.match(result.stopped ?? "", /^count\.mjs could not be started: spawn .*ENOENT/);
  assert.notEqual(countHalt(result), null);
  assert.deepEqual(signals, []);
});

test("a real call that exits 4 while a detached descendant holds its output settles within the release bound", async () => {
  const holder = "setTimeout(() => {}, 20000)";
  const script = `require("node:child_process").spawn(process.execPath, ["-e", ${JSON.stringify(holder)}], { detached: true, stdio: ["ignore", "inherit", "inherit"] }).unref(); console.log("started"); process.exit(4);`;
  const child = spawn(process.execPath, ["-e", script], { stdio: ["ignore", "pipe", "pipe"], detached: process.platform !== "win32" });
  /** @type {string[]} */
  const signals = [];
  let wrote = "";
  const began = Date.now();
  const result = await superviseCall(child, { label: "count.mjs", limitMs: Infinity, idleMs: Infinity, signalGroup: (_, s) => signals.push(s), write: (c) => (wrote += c), releaseMs: 500 });
  assert.ok(Date.now() - began < 10_000, `took ${Date.now() - began} ms`);
  assert.equal(result.code, 4);
  assert.match(result.stopped ?? "", /exited 4 but its output stayed open/);
  assert.match(wrote, /started/);
  assert.deepEqual(signals, []);
});

test("an unattended run-all.mjs whose count exits 4 while a descendant holds its output open still stops the round", { skip: process.platform !== "linux" && "an unattended round runs on Linux only" }, async () => {
  const bench = resolve(import.meta.dirname, "..");
  const root = mkdtempSync(join(tmpdir(), "run-all-held-"));
  try {
    const copy = join(root, "bench");
    for (const file of importClosure(join(import.meta.dirname, "run-all.mjs"))) {
      mkdirSync(dirname(join(copy, relative(bench, file))), { recursive: true });
      copyFileSync(file, join(copy, relative(bench, file)));
    }
    const here = join(copy, "fullstack");
    // A descendant in a session of its own (out of the call's group) holds the output for 60 s, bounded by itself.
    writeFileSync(join(here, "count.mjs"), `import { appendFileSync } from "node:fs";\nimport { spawn } from "node:child_process";\nappendFileSync(${JSON.stringify(join(here, "ran.txt"))}, "count.mjs\\n");\nspawn(process.execPath, ["-e", "setTimeout(() => {}, 60000)"], { detached: true, stdio: ["ignore", "inherit", "inherit"] }).unref();\nprocess.exit(4);\n`);
    for (const script of ["conform.mjs", "summarize.mjs"]) writeFileSync(join(here, script), `import { appendFileSync } from "node:fs";\nappendFileSync(${JSON.stringify(join(here, "ran.txt"))}, ${JSON.stringify(script)} + "\\n");\nprocess.exit(0);\n`);
    const scratch = join(root, "tmp");
    mkdirSync(scratch);
    const child = spawn(process.execPath, [join(here, "run-all.mjs"), "r1", "10", "count", "conform", "--unattended"], {
      cwd: here, env: { PATH: dirname(process.execPath), HOME: scratch, TMPDIR: scratch, BENCH_APP_CPUS: "1" }, stdio: ["ignore", "pipe", "pipe"],
    });
    let said = "";
    for (const stream of [child.stdout, child.stderr]) stream.on("data", (d) => (said += d));
    const bound = outputReleaseMs + 20_000;
    const exit = await Promise.race([new Promise((done) => child.on("exit", done)), wait(bound).then(() => "pending")]);
    if (exit === "pending") child.kill("SIGKILL");
    assert.notEqual(exit, "pending", `run-all.mjs did not end within ${bound} ms of a count that exited 4: ${said}`);
    assert.equal(exit, 1, said);
    assert.deepEqual(readFileSync(join(here, "ran.txt"), "utf8").split("\n").filter(Boolean), ["count.mjs"], said);
    assert.deepEqual(readFileSync(join(here, "results-r1.progress"), "utf8").split("\n").filter(Boolean).map(stepEvent), ["boot", "start count", "failed"], said);
    assert.match(readFileSync(join(here, "results", "r1", "skipped.txt"), "utf8"), /step count skipped: count\.mjs exited 4: a perf it started was not seen to end/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a restart on a progress file cut short writes nothing over it, so a start stopped part way leaves the next start the same refusal", { skip: process.platform !== "linux" && "an unattended round runs on Linux only" }, async () => {
  const bench = resolve(import.meta.dirname, "..");
  const root = mkdtempSync(join(tmpdir(), "run-all-torn-"));
  try {
    const copy = join(root, "bench");
    for (const file of importClosure(join(import.meta.dirname, "run-all.mjs"))) {
      mkdirSync(dirname(join(copy, relative(bench, file))), { recursive: true });
      copyFileSync(file, join(copy, relative(bench, file)));
    }
    const here = join(copy, "fullstack");
    for (const script of ["count.mjs", "conform.mjs", "summarize.mjs"]) writeFileSync(join(here, script), `import { appendFileSync } from "node:fs";\nappendFileSync(${JSON.stringify(join(here, "ran.txt"))}, ${JSON.stringify(script)} + "\\n");\nprocess.exit(0);\n`);
    const torn = "t boot\nt start co";
    writeFileSync(join(here, "results-r1.progress"), torn);
    // The first restart stops dead (as a power loss would) right after any progress line it writes is synced.
    const patch = join(root, "stop-after-sync.mjs");
    writeFileSync(patch, `import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
const write = fs.writeSync, sync = fs.fsyncSync;
let wrote = null;
fs.writeSync = function (fd, ...rest) { const n = write.call(this, fd, ...rest); wrote = fd; return n; };
fs.fsyncSync = function (fd) { sync.call(this, fd); if (fd === wrote) process.kill(process.pid, "SIGKILL"); };
syncBuiltinESMExports();
`);
    const scratch = join(root, "tmp");
    mkdirSync(scratch);
    /** Each start's output and the progress file after it. @type {[string, string, string][]} */
    const starts = [];
    for (const start of ["stopped after its first write", "next"]) {
      const child = spawn(process.execPath, [...(start === "next" ? [] : ["--import", pathToFileURL(patch).href]), join(here, "run-all.mjs"), "r1", "10", "count", "conform", "--unattended"], {
        cwd: here, env: { PATH: dirname(process.execPath), HOME: scratch, TMPDIR: scratch, BENCH_APP_CPUS: "1" }, stdio: ["ignore", "pipe", "pipe"],
      });
      let said = "";
      for (const stream of [child.stdout, child.stderr]) stream.on("data", (d) => (said += d));
      await new Promise((done) => child.on("close", done));
      starts.push([start, said, readFileSync(join(here, "results-r1.progress"), "utf8")]);
    }
    const ran = existsSync(join(here, "ran.txt")) ? readFileSync(join(here, "ran.txt"), "utf8").split("\n").filter(Boolean) : [];
    assert.deepEqual(ran, [], `count dispatched past a cut progress line: ${JSON.stringify(starts)}`);
    for (const [start, said, text] of starts) {
      assert.equal(text, torn, `${start}: ${said}`);
      assert.match(said, /round failed: the round's progress file ends in a line cut short/, start);
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a round started from a step and then restarted goes on after the step it was in", () => {
  assert.deepEqual(resumeAt("t start api\n", "api"), { ended: null, skip: "api", app: null, next: "count", boots: 0, built: [] });
});

test("a start cut short before its first step still counts", () => {
  assert.deepEqual(resumeAt("t boot\nt boot\n"), { ended: null, skip: null, app: null, next: "cold-start", boots: 2, built: [] });
});

test("a round starts at most once a step and twice more", () => {
  assert.equal(mayStart(0), true);
  assert.equal(mayStart(steps.length + 1), true);
  assert.equal(mayStart(steps.length + 2), false);
});

test("a round that ended does not start again", () => {
  assert.equal(resumeAt("t start browser\nt end browser\nt start summary\nt finished\n").ended, "finished");
  assert.equal(resumeAt("t boot\nt failed\n").ended, "failed");
});

test("the summary is not a step: a restart in it runs the summary again", () => {
  const state = resumeAt("t start build\nt end build\nt start summary\n");
  assert.equal(state.skip, null);
  assert.equal(state.next, null);
});

test("every step has calls, each with a time limit, in the steps' order", () => {
  const all = calls("r10", "10", ["corten", "nextjs"], ["http://localhost:18410", "http://localhost:18411"]);
  assert.deepEqual([...new Set(all.map(([step]) => step))], steps);
  for (const [, limit] of all) assert.ok(limit > 0 && limit <= 220);
  const browser = all.filter(([step]) => step === "browser").at(-1);
  assert.deepEqual(browser?.slice(2), ["browser.mjs", "corten=http://localhost:18410", "nextjs=http://localhost:18411", "runs=10", "out=r10/browser.json"]);
});

test("the builds come last, one call an app", () => {
  const all = calls("r13", "10", ["corten", "nextjs"], ["http://localhost:18410", "http://localhost:18411"]);
  assert.equal(steps.at(-1), "build");
  assert.deepEqual(all.filter(([step]) => step === "build").map((c) => c.slice(2)), [["build.mjs", "r13", "corten"], ["build.mjs", "r13", "nextjs"]]);
});

test("the compiled apps build first, the others in the order given", () => {
  for (const name of compiledFirst) assert.ok(name in apps, `${name} is not an app`);
  const order = calls("r13", "10", ["nextjs", "django", "gin", "corten", "leptos"], ["u1", "u2", "u3", "u4", "u5"]).filter(([step]) => step === "build").map((c) => c.at(-1));
  assert.deepEqual(order, ["corten", "leptos", "gin", "nextjs", "django"]);
});

test("a full-stack round's calls and its build budget fit in its unit's hours, for every number of passes", () => {
  const names = Object.keys(apps);
  assert.equal(hoursFor(1), fullstackHours);
  for (let passes = 1; passes <= maxPasses; passes += 1) {
    const all = calls("r13", "10", names, names.map((_, i) => `u${i}`), [], passes);
    // Every app may take its full wait to start before the browser step.
    const measuring = all.filter(([step]) => step !== "build").reduce((n, [, limit]) => n + limit, 0) + names.length * startMinutes;
    // The budget stops new builds; the last one started may still run to its own limit.
    const lastBuild = Math.max(...all.filter(([step]) => step === "build").map(([, limit]) => limit));
    const hours = hoursFor(passes);
    assert.ok(measuring + buildBudgetMinutes + lastBuild + 10 <= hours * 60, `${passes} passes: ${measuring} + ${buildBudgetMinutes} + ${lastBuild} + 10 (the summary) minutes do not fit in ${hours} hours`);
  }
});

test("each load call runs the round's passes, with that many times one pass's limit", () => {
  const one = calls("r15", "10", ["corten"], ["u1"]).filter(([, , script]) => script === "run-ssr.mjs");
  const three = calls("r15", "10", ["corten"], ["u1"], [], 3).filter(([, , script]) => script === "run-ssr.mjs");
  assert.equal(one.length, 4);
  for (const [i, call] of three.entries()) {
    assert.equal(call[1], one[i][1] * 3);
    assert.equal(call.at(-1), "3");
    assert.equal(one[i].at(-1), "1");
  }
});

test("BENCH_APPS keeps only the apps it names, in the catalog's order, and pageApps leaves out those without pages", () => {
  const list = (/** @type {string} */ only) => spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); console.log(JSON.stringify([Object.keys(a.apps), Object.keys(a.pageApps)]))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...process.env, BENCH_APPS: only } });
  const picked = list("aspnet-aot, corten,aspnet");
  assert.equal(picked.status, 0, picked.stderr);
  assert.deepEqual(JSON.parse(picked.stdout), [["corten", "aspnet", "aspnet-aot"], ["corten", "aspnet"]]);
  assert.match(list("aspnet").stderr, /must include corten/);
  assert.match(list("corten,nope").stderr, /names nope, which is not an app/);
});

test("count.mjs has perf watch the app's pinned cores on a bench host, and every core elsewhere", () => {
  const cpus = (/** @type {Record<string, string>} */ env) => {
    const r = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); console.log(JSON.stringify([a.countCpus, a.appCpus]))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...process.env, BENCH_APP_CPUS: "", ...env } });
    assert.equal(r.status, 0, r.stderr);
    return JSON.parse(r.stdout);
  };
  // The cores perf watches are the ones Docker pins the app to.
  assert.deepEqual(cpus({ BENCH_APP_CPUS: "1" }), [["-C", "1"], ["--cpuset-cpus", "1"]]);
  assert.deepEqual(cpus({ BENCH_APP_CPUS: "1-2" }), [["-C", "1-2"], ["--cpuset-cpus", "1-2"]]);
  assert.deepEqual(cpus({})[0], ["-a"]);
});

test("count.mjs counts user and kernel instructions in two perf sessions, never in one (#2151)", () => {
  // Each session starts with its events disabled and takes enable and disable on its control
  // descriptor, acknowledging each, so a count knows perf counted over its whole load (#2183).
  const control = ["--delay=-1", "--control=fd:3,4"];
  assert.deepEqual(perfCountArgs(["-C", "1"], "app.scope", passEvents("main")), [
    "stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", ...control, "-e",
    "cycles:u,cycles:k,instructions:u,L1-icache-load-misses:u",
    "-G", "app.scope,app.scope,app.scope,app.scope",
  ]);
  assert.deepEqual(perfCountArgs(["-C", "1"], "app.scope", passEvents("main", true)), [
    "stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", ...control, "-e", "instructions:u", "-G", "app.scope",
  ]);
  assert.deepEqual(perfCountArgs(["-C", "1"], "app.scope", passEvents("kernel")), [
    "stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", ...control, "-e", "instructions:k", "-G", "app.scope",
  ]);
  // The kernel pass already counts its one event: retrying it "with instructions only" is the same set.
  assert.deepEqual(passEvents("kernel", true), ["instructions:k"]);
  // Every set a count or its probe gives perf holds at most one of the two, and a list that holds both is refused.
  for (const set of [passEvents("main"), passEvents("main", true), passEvents("kernel"), ...PROBE_SETS]) {
    assert.ok(!(set.includes("instructions:u") && set.includes("instructions:k")), set.join(","));
  }
  assert.deepEqual(PROBE_SETS, [["instructions:u"], ["instructions:k"], passEvents("main")]);
  for (const both of [["instructions:u", "instructions:k"], ["instructions:k", "cycles:u", "instructions:u"]]) {
    assert.throws(() => perfCountArgs(["-C", "1"], "app.scope", both), /instructions:u and instructions:k in one session/);
    assert.throws(() => perfProbeArgs(["-C", "1"], both), /instructions:u and instructions:k in one session/);
  }
  // The list is checked as perf reads it once joined: an entry that holds a comma is two events.
  for (const joined of [["instructions:u,instructions:k"], ["cycles:u,cycles:k", "instructions:u,instructions:k"], ["instructions:k, instructions:u"]]) {
    assert.throws(() => perfCountArgs(["-C", "1"], "app.scope", joined), /instructions:u and instructions:k in one session/, joined.join("|"));
    assert.throws(() => perfProbeArgs(["-C", "1"], joined), /instructions:u and instructions:k in one session/, joined.join("|"));
  }
  // Anything but the three sets a count gives perf, exactly as it gives them, is refused.
  for (const other of [["instructions:u "], [" instructions:k"], ["instructions:u", "cycles:k"], ["cycles:u,cycles:k,instructions:u,L1-icache-load-misses:u"], [...passEvents("main")].reverse(), [], ["instructions:u", "instructions:u"], "instructions:u", [1]]) {
    assert.throws(() => perfCountArgs(["-C", "1"], "app.scope", /** @type {any} */ (other)), /not one of the event sets a count gives it|not a list of event names/, JSON.stringify(other));
    assert.throws(() => perfProbeArgs(["-C", "1"], /** @type {any} */ (other)), /not one of the event sets a count gives it|not a list of event names/, JSON.stringify(other));
  }
  for (const set of PROBE_SETS) assert.doesNotThrow(() => perfProbeArgs(["-C", "1"], set));
  assert.throws(() => passEvents("both"), /unknown perf pass/);
  // The probe asks for a row a CPU (-A) as the count does, so it sees each row named as the count will (#2232).
  assert.deepEqual(perfProbeArgs(["-C", "1"], ["instructions:k"]), ["stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", "-e", "instructions:k", "--", "sleep", "1"]);
});

test("perf's CPUs are every CPU or a CPU list, so nothing else (another -e) reaches its arguments in a count or a probe", () => {
  // The positive forms: every CPU, one CPU, a range, a list of both.
  for (const cpus of [["-a"], ["-C", "1"], ["-C", "1-2"], ["-C", "0,2-3,7"]]) {
    assert.deepEqual(perfCountArgs(cpus, "app.scope", passEvents("kernel")).slice(1, 1 + cpus.length), cpus);
    assert.deepEqual(perfProbeArgs(cpus, ["instructions:k"]).slice(1, 1 + cpus.length), cpus);
  }
  // A CPU argument that carries another event, or anything but those forms, is refused before perf runs.
  for (const cpus of [
    ["-C", "1", "-e", "instructions:u"], ["-a", "-e", "instructions:u"], ["-e", "instructions:u"], ["-C", "1 -e instructions:u"],
    ["-C", "1,-e"], ["-C", "-e"], ["-C", ""], ["-C"], [], ["-C", "1", "-C", "2"], ["--cpu=1"], "-a", ["-C", 1], ["-a", "-a"],
  ]) {
    assert.throws(() => perfCountArgs(/** @type {any} */ (cpus), "app.scope", passEvents("kernel")), /not -a or -C with a CPU list/, JSON.stringify(cpus));
    assert.throws(() => perfProbeArgs(/** @type {any} */ (cpus), ["instructions:k"]), /not -a or -C with a CPU list/, JSON.stringify(cpus));
  }
});

// Constructed count rows, with the default cache name captured on perf 6.8.12 with -A (#2232).
const mainText = (cacheEvent = "L1-icache-load-misses [cpu]") => [
  "# started on bench host",
  "CPU1,12345,,instructions:u,app.scope,60000,100.00,",
  "CPU1,5678,,cycles:u,app.scope,60000,100.00,",
  "CPU1,0,,cycles:k,app.scope,60000,100.00,",
  `CPU1,87,,${cacheEvent},app.scope,60000,100.00,`,
].join("\n");
const userInstructions = "CPU1,12345,,instructions:u,app.scope,60000,100.00,";
const kernelInstructions = "CPU1,1234,,instructions:k,app.scope,60000,100.00,";
const pass = (text, requests = 10, failed = 0) => ({ counts: parsePerCpuCounts(text, [1]), requests, failed });
/** measurePerfCounts over perf rows of CPU 1, the CPU these counts give perf. */
const measure = (/** @type {any} */ collect, /** @type {any} */ warn, /** @type {any} */ expected = {}) => measurePerfCounts(collect, warn, { cpus: [1], ...expected });

test("count.mjs reads each count over its own pass's load", () => {
  // The two aliases captured on perf 6.8.12, with and without -A, and the name as asked (constructed).
  for (const cacheEvent of ["L1-icache-load-misses [cpu]", "L1-icache-load-misses", "L1-icache-load-misses:u"]) {
    assert.deepEqual(countRow(pass(mainText(cacheEvent)), pass(kernelInstructions)), {
      requests: 10, failed: 0, kernelPass: { requests: 10, failed: 0 }, userPerRequest: 1235, kernelPerRequest: 123,
      userCyclesPerRequest: 568, kernelCyclesPerRequest: 0, userL1iMissesPerRequest: 9,
      perfRunningPct: { "instructions:u": 100, "instructions:k": 100, "cycles:u": 100, "cycles:k": 100, "L1-icache-load-misses:u": 100 },
      perfDiagnostics: {},
    });
  }
  // Kernel instructions are divided by the kernel pass's requests, the rest by the main pass's.
  const row = countRow(pass(mainText(), 10, 1), pass(kernelInstructions, 2, 0));
  assert.deepEqual([row.requests, row.failed, row.kernelPass, row.userPerRequest, row.kernelPerRequest], [10, 1, { requests: 2, failed: 0 }, 1235, 617]);
});

test("a count's events are summed over each CPU perf was given, and kept only when every one of them counted with full coverage", () => {
  // perf 6.1's rows a CPU (`-A -x , -G`), as it printed them for a cgroup that ran on CPU 0 alone:
  // CPU 1's counter never ran, and perf still prints 100.00 for it, as its own total read 100% too.
  const real = [
    "CPU0,2166251060,,instructions:u,pt,900798000,100.00,,",
    "CPU1,<not counted>,,instructions:u,pt,0,100.00,,",
  ].join("\n");
  // Perf given CPU 0 alone: its one row, counted.
  assert.deepEqual(parsePerCpuCounts(real.split("\n")[0], [0]).get("instructions:u"), { count: 2166251060, runningPct: 100, error: null });
  assert.deepEqual(parsePerCpuCounts(real, [0, 1]).get("instructions:u"), { count: null, runningPct: 100, error: "CPU 1: <not counted>" });
  // Each CPU's count is summed; the percentage is the lowest CPU's.
  const two = (/** @type {string} */ second) => `CPU0,100,,instructions:k,app.scope,5000,100.00,,\n${second}`;
  assert.deepEqual(parsePerCpuCounts(two("CPU1,23,,instructions:k,app.scope,7000,100.00,,"), [0, 1]).get("instructions:k"), { count: 123, runningPct: 100, error: null });
  assert.deepEqual(parsePerCpuCounts(two("CPU1,23,,instructions:k,app.scope,7000,40.00,,"), [0, 1]).get("instructions:k"), { count: 123, runningPct: 40, error: null });
  for (const [text, cpus, error] of [
    // A CPU with a count and no running time, one with no row, one perf was not given, one twice.
    [two("CPU1,0,,instructions:k,app.scope,0,100.00,,"), [0, 1], "CPU 1: no running time, so perf is not shown to have counted there"],
    [two(""), [0, 1], "no row for CPU 1"],
    [two("CPU2,23,,instructions:k,app.scope,7000,100.00,,"), [0, 1], "a row for CPU 2, which perf was not given"],
    [two("CPU0,23,,instructions:k,app.scope,7000,100.00,,"), [0], "two rows for CPU 0"],
    // Counts whose sum is not exact.
    [two(`CPU1,${2 ** 53},,instructions:k,app.scope,7000,100.00,,`), [0, 1], "its CPUs' counts sum past 2^53 - 1"],
    // A percentage past 100, which the lowest of the CPUs' would otherwise read as 100, on either CPU.
    [two("CPU1,23,,instructions:k,app.scope,7000,101.00,,"), [0, 1], "CPU 1: running percentage 101.00 is outside 0 to 100"],
    [`CPU0,100,,instructions:k,app.scope,5000,100.01,,\nCPU1,23,,instructions:k,app.scope,7000,100.00,,`, [0, 1], "CPU 0: running percentage 100.01 is outside 0 to 100"],
    [two(`CPU1,23,,instructions:k,app.scope,7000,${"9".repeat(400)},,`), [0, 1], `CPU 1: running percentage ${"9".repeat(400)} is outside 0 to 100`],
    // Read from its digits, not its conversion: a hair above 100, or below it, converts to exactly 100.
    [two("CPU1,23,,instructions:k,app.scope,7000,100.000000000000001,,"), [0, 1], "CPU 1: running percentage 100.000000000000001 is outside 0 to 100"],
    [two("CPU1,23,,instructions:k,app.scope,7000,0100.0000000000000001,,"), [0, 1], "CPU 1: running percentage 0100.0000000000000001 is outside 0 to 100"],
    [two("CPU1,23,,instructions:k,app.scope,7000,99.99999999999999999,,"), [0, 1], "CPU 1: running percentage 99.99999999999999999 is below 100 but converts to 100"],
  ]) assert.equal(parsePerCpuCounts(/** @type {string} */ (text), /** @type {number[]} */ (cpus)).get("instructions:k")?.error, error, String(text));
  // The controls: exactly 100 however it is written, and a percentage below 100 kept as such.
  for (const text of ["100", "100.00", "0100.000", "100.000000000000000000"]) assert.deepEqual(parsePerCpuCounts(two(`CPU1,23,,instructions:k,app.scope,7000,${text},,`), [0, 1]).get("instructions:k"), { count: 123, runningPct: 100, error: null }, text);
  assert.deepEqual(parsePerCpuCounts(two("CPU1,23,,instructions:k,app.scope,7000,99.99,,"), [0, 1]).get("instructions:k"), { count: 123, runningPct: 99.99, error: null });
  // A total (no CPU column) is not a count's row at all.
  assert.equal(parsePerCpuCounts("123,,instructions:k,app.scope,7000,100.00,,", [1]).get("instructions:k"), undefined);
  // The row a count keeps from such a CPU is none: the counter is unusable and named.
  const row = countRow({ counts: parsePerCpuCounts(real.replaceAll("instructions:u", "instructions:k").replaceAll(",pt,", ",app.scope,"), [0, 1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(real.replaceAll("instructions:u", "instructions:k"), [0, 1]), requests: 10, failed: 0 });
  assert.equal(row.kernelPerRequest, null);
  assert.equal(row.perfDiagnostics["instructions:k"], "CPU 1: <not counted>");
});

// perf 6.8.12's rows under the count's own arguments (`-A -x , --log-fd 1 --delay=-1
// --control=fd:3,4 -e <set> -G <cgroup>` once an event, enabled and disabled on its control
// descriptor), captured for a cgroup that ran a loop on CPU 1. In this capture perf 6.8.12 omits the
// cache event's modifier and, with -A, adds its PMU's name in brackets (#2232).
const capturedMain = [
  "CPU1,3377767514,,cycles:u,system.slice/fix2232-load.scope,1003410720,100.00,,",
  "CPU1,10411677,,cycles:k,system.slice/fix2232-load.scope,1003410720,100.00,,",
  "CPU1,9950791311,,instructions:u,system.slice/fix2232-load.scope,1003410720,100.00,2.95,insn per cycle",
  "CPU1,168544,,L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1003410720,100.00,,",
].join("\n");
const capturedKernel = "CPU1,5867300,,instructions:k,system.slice/fix2232-load.scope,1002123385,100.00,,";
// The same, given CPUs 0 and 1: the cgroup never ran on CPU 0, so its counters never ran.
const capturedTwoCpus = [
  "CPU0,<not counted>,,cycles:u,system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,3384523830,,cycles:u,system.slice/fix2232-load.scope,1005516174,100.00,,",
  "CPU0,<not counted>,,cycles:k,system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,10837258,,cycles:k,system.slice/fix2232-load.scope,1005516174,100.00,,",
  "CPU0,<not counted>,,instructions:u,system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,9939947865,,instructions:u,system.slice/fix2232-load.scope,1005516174,100.00,2.94,insn per cycle",
  "CPU0,<not counted>,,L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,173282,,L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1005516174,100.00,,",
].join("\n");

test("a count reads perf's instruction-cache row by the name perf prints it with -A, and no other name (#2232)", async () => {
  const l1i = "L1-icache-load-misses:u";
  assert.deepEqual(parsePerCpuCounts(capturedMain, [1]).get(l1i), { count: 168544, runningPct: 100, error: null });
  const row = countRow({ counts: parsePerCpuCounts(capturedMain, [1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(capturedKernel, [1]), requests: 10, failed: 0 });
  assert.deepEqual([row.userL1iMissesPerRequest, row.userPerRequest, row.kernelPerRequest, row.perfRunningPct[l1i], row.perfDiagnostics], [16854, 995079131, 586730, 100, {}]);
  // Through both passes, as count.mjs reads them.
  const measured = await measure((p) => ({ text: p === "main" ? capturedMain : capturedKernel, summary: countSummary(10) }), assert.fail);
  assert.equal(measured.userL1iMissesPerRequest, 16854);
  // None of these names is read as the event the kit asked for.
  for (const other of [
    "L1-icache-load-misses [cpu_core]", // constructed; v6.8 uses the slash form for hybrid PMUs
    "cpu_core/L1-icache-load-misses/", // v6.8 source: "%s/%s/"
    "cpu/L1-icache-load-misses/u", // captured on perf 6.8.12 when asked by this name
    "L1-dcache-load-misses [cpu]", "L1-icache-loads [cpu]", // other events, using v6.8's bracket form
  ]) {
    const text = capturedMain.replace("L1-icache-load-misses [cpu]", other);
    assert.equal(parsePerCpuCounts(text, [1]).get(l1i), undefined, other);
    const kept = countRow({ counts: parsePerCpuCounts(text, [1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(capturedKernel, [1]), requests: 10, failed: 0 });
    assert.equal(kept.userL1iMissesPerRequest, null, other);
    assert.equal(kept.perfDiagnostics[l1i], "no perf row", other);
  }
  // 7e5996294's guarantee holds for the row read so: a CPU it was given that did not count, a CPU
  // with no row (CPU 0's dropped from the capture), a row with no running percentage (CPU 1's
  // emptied), and a CPU given the event twice, bare and with its PMU's name.
  assert.equal(parsePerCpuCounts(capturedTwoCpus, [0, 1]).get(l1i)?.error, "CPU 0: <not counted>");
  const noRow = capturedTwoCpus.split("\n").filter((l) => !l.startsWith("CPU0,<not counted>,,L1-icache")).join("\n");
  assert.equal(parsePerCpuCounts(noRow, [0, 1]).get(l1i)?.error, "no row for CPU 0");
  const noPct = capturedMain.replace("L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1003410720,100.00", "L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1003410720,");
  const unpct = countRow({ counts: parsePerCpuCounts(noPct, [1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(capturedKernel, [1]), requests: 10, failed: 0 });
  assert.equal(unpct.userL1iMissesPerRequest, null);
  assert.equal(unpct.perfDiagnostics[l1i], "missing or invalid perf running percentage");
  const twice = `${capturedMain}\nCPU1,168544,,L1-icache-load-misses,system.slice/fix2232-load.scope,1003410720,100.00,,`;
  assert.equal(parsePerCpuCounts(twice, [1]).get(l1i)?.error, "two rows for CPU 1");
});

test("a count's CPUs are -C's list or every online CPU, and a count with none to read runs no load", async () => {
  assert.deepEqual(selectedCpus(["-C", "1"], undefined), [1]);
  assert.deepEqual(selectedCpus(["-C", "0,2-3,7"], undefined), [0, 2, 3, 7]);
  assert.deepEqual(selectedCpus(["-a"], "0-3\n"), [0, 1, 2, 3]);
  for (const [cpus, online] of [[["-a"], undefined], [["-a"], ""], [["-a"], "0-x"], [["-C", "3-1"], undefined], [["-C", "0-999999"], undefined], [["-C", "1", "-e", "x"], undefined]]) {
    assert.throws(() => selectedCpus(cpus, online), /cannot tell which CPUs perf counts on|not -a or -C with a CPU list/, JSON.stringify([cpus, online]));
  }
  for (const expected of [undefined, {}, { cpus: [] }, { cpus: ["1"] }]) {
    let ran = false;
    await assert.rejects(measurePerfCounts(() => { ran = true; return {}; }, assert.fail, /** @type {any} */ (expected)), /not a list of CPU numbers/);
    assert.equal(ran, false);
  }
});

test("perf's acknowledgments are bound to its commands: one to each, in order, and no other", async () => {
  // perf 6.1's "ack\n\0" for each command, however its bytes arrive.
  const fine = acknowledgments(1000);
  const enabled = fine.command();
  fine.data("ac");
  fine.data("k\n");
  assert.equal(await enabled, "ack");
  const disabled = fine.command();
  fine.data("\0ack\n\0");
  assert.equal(await disabled, "ack");
  fine.end();
  assert.equal(fine.error(), null);
  // Two acknowledgments after enable and none after disable: a fault, whether they come together or apart.
  for (const apart of [false, true]) {
    const two = acknowledgments(50);
    const first = two.command();
    if (apart) { two.data("ack\n\0"); await new Promise((r) => setTimeout(r, 5)); two.data("ack\n\0"); } else two.data("ack\n\0ack\n\0");
    assert.equal(await first, "ack");
    assert.match(String(two.error()), /perf acknowledged 2 commands where it had been given 1/);
    assert.equal(await two.command(), "fault");
  }
  // An acknowledgment before its command, or one too many after the last.
  const early = acknowledgments(50);
  early.data("ack\n\0");
  assert.match(String(early.error()), /acknowledged 1 commands where it had been given 0/);
  const late = acknowledgments(50);
  const one = late.command();
  late.data("ack\n\0");
  assert.equal(await one, "ack");
  late.data("ack\n\0");
  late.end();
  assert.match(String(late.error()), /acknowledged 2 commands where it had been given 1/);
  // None within the bound, perf ending first, or anything else on the descriptor.
  const silent = acknowledgments(30);
  assert.equal(await silent.command(), "timeout");
  const ended = acknowledgments(1000);
  const waiting = ended.command();
  ended.end();
  assert.equal(await waiting, "closed");
  assert.equal(ended.error(), null);
  const other = acknowledgments(1000);
  const asked = other.command();
  other.data("nack\n");
  assert.equal(await asked, "fault");
  assert.match(String(other.error()), /perf wrote "nack" on its acknowledgment descriptor/);
  const cut = acknowledgments(1000);
  const cutAsked = cut.command();
  cut.data("ac");
  cut.end();
  assert.equal(await cutAsked, "closed");
  assert.match(String(cut.error()), /perf left "ac" on its acknowledgment descriptor/);
  // Part of a line written before a command is given cannot answer it, however the rest arrives:
  // "ack\n\0ac" during enable, then disable, then "k\n\0" is a fault, not an ack for both.
  const split = acknowledgments(1000);
  const splitEnable = split.command();
  split.data("ack\n\0ac");
  assert.equal(await splitEnable, "ack");
  const splitDisable = split.command();
  split.data("k\n\0");
  assert.equal(await splitDisable, "fault");
  assert.match(String(split.error()), /perf wrote "\\u0000ac" on its acknowledgment descriptor before command 2 was given/);
  // The control: the NUL after an "ack\n", alone or split from it, is no fragment.
  const nul = acknowledgments(1000);
  const nulEnable = nul.command();
  nul.data("ack\n");
  assert.equal(await nulEnable, "ack");
  nul.data("\0");
  const nulDisable = nul.command();
  nul.data("ack\n\0");
  assert.equal(await nulDisable, "ack");
  nul.end();
  assert.equal(nul.error(), null);
  // One command at a time.
  const busy = acknowledgments(30);
  const pending = busy.command();
  assert.throws(() => busy.command(), /still waiting/);
  await pending;
});

test("the summary says which load each key's kernel instructions are from: a second load, the same load, or both across its runs", () => {
  const here = import.meta.dirname;
  const round = `kernel-load-test-${process.pid}-${Date.now()}`;
  const dir = join(here, "results", round);
  mkdirSync(dir);
  try {
    const run = (/** @type {boolean} */ second) => ({ requests: 5000, failed: 0, ...(second ? { kernelPass: { requests: 5000, failed: 0 } } : {}), userPerRequest: 75000, kernelPerRequest: 26000 });
    writeFileSync(join(dir, "instructions.json"), JSON.stringify({ "corten/page": [run(true), run(true), run(true)], "corten/json": [run(false), run(false), run(false)], "corten/page/api": [run(false), run(true), run(true)] }));
    const result = spawnSync(process.execPath, [join(here, "summarize.mjs"), round], { encoding: "utf8", windowsHide: true, timeout: 15_000, env: { ...process.env, BENCH_TIER: "defaults", BENCH_APPS: "corten" } });
    assert.equal(result.status, 0, result.stderr);
    const summary = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
    assert.deepEqual(Object.fromEntries(Object.entries(summary.instructions).map(([k, v]) => [k, /** @type {any} */ (v).kernelLoad])), { "corten/page": "second", "corten/json": "same", "corten/page/api": "mixed" });
    const lines = result.stdout.split("\n");
    assert.ok(lines.some((l) => l.startsWith("| corten/page |") && l.includes("kernel over a second load")), result.stdout);
    assert.ok(lines.some((l) => l.startsWith("| corten/json |") && l.includes("kernel over the same load") && !l.includes("second")), result.stdout);
    assert.ok(lines.some((l) => l.startsWith("| corten/page/api |") && l.includes("kernel over the same load in some runs, a second in others")), result.stdout);
    assert.ok(!result.stdout.includes("kernel over its second"), result.stdout);
  } finally {
    assert.equal(dirname(dir), join(here, "results"));
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the Fullstack summary distinguishes unavailable browser heap from a measured zero", () => {
  const here = import.meta.dirname;
  const dir = mkdtempSync(join(here, "results", "browser-heap-test-"));
  const round = relative(join(here, "results"), dir);
  try {
    const heap = (/** @type {string} */ profile, /** @type {unknown[]} */ values) =>
      values.map((jsHeapUsedMB) => ({ profile, app: "corten", sortWorked: true, jsHeapUsedMB }));
    writeFileSync(join(dir, "browser.json"), JSON.stringify([
      ...heap("missing", [undefined, null, "12.4", -1]),
      ...heap("zero", [0]),
      ...heap("partial", [null, null, null, null, 2.26]),
    ]));
    const result = spawnSync(process.execPath, [join(here, "summarize.mjs"), round], { encoding: "utf8", windowsHide: true, timeout: 15_000, env: { ...process.env, BENCH_TIER: "defaults", BENCH_APPS: "corten" } });
    assert.equal(result.status, 0, result.stderr);
    const { browser } = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
    assert.equal(browser["missing/corten"].heapMB.med, null);
    assert.equal(browser["missing/corten"].n, 4);
    assert.equal(browser["zero/corten"].heapMB.med, 0);
    assert.equal(browser["partial/corten"].heapMB.med, 2.3);
    assert.match(result.stdout, /^\| missing\/corten \|.*\| heap unavailable \| ok \|/m);
    assert.match(result.stdout, /^\| zero\/corten \|.*\| heap 0 MB \| ok \|/m);
  } finally {
    assert.equal(dirname(dir), join(here, "results"));
    rmSync(dir, { recursive: true, force: true });
  }
});

test("count.mjs keeps instructions when optional perf events are unavailable", () => {
  const main = pass([userInstructions, "CPU1,<not supported>,,cycles:u,app.scope,0,100.00,", "CPU1,<not counted>,,cycles:k,app.scope,0,100.00,"].join("\n"));
  assert.deepEqual(JSON.parse(JSON.stringify(countRow(main, pass(kernelInstructions)))), {
    requests: 10, failed: 0, kernelPass: { requests: 10, failed: 0 }, userPerRequest: 1235, kernelPerRequest: 123,
    userCyclesPerRequest: null, kernelCyclesPerRequest: null, userL1iMissesPerRequest: null,
    perfRunningPct: { "instructions:u": 100, "instructions:k": 100, "cycles:u": 100, "cycles:k": 100, "L1-icache-load-misses:u": null },
    perfDiagnostics: {
      "cycles:u": "CPU 1: <not supported>", "cycles:k": "CPU 1: <not counted>", "L1-icache-load-misses:u": "no perf row",
    },
  });
});

function countSummary(count, failed = 0, checksFailed = 0) {
  return { metrics: {
    http_reqs: { count },
    http_req_failed: { passes: failed },
    checks: { passes: count - checksFailed, fails: checksFailed },
  } };
}

test("count.mjs runs the main pass, then the kernel pass, and reads a pass's own events only", async () => {
  const calls = [];
  const row = await measure((p, instructionsOnly) => {
    calls.push([p, instructionsOnly]);
    // A row of the other pass's event in a pass's output is not read from it.
    return p === "main"
      ? { text: `${mainText()}\nCPU1,999,,instructions:k,app.scope,60000,100.00,`, summary: countSummary(10) }
      : { text: `${kernelInstructions}\nCPU1,1,,cycles:u,app.scope,60000,100.00,`, summary: countSummary(10) };
  }, assert.fail);
  assert.deepEqual(calls, [["main", false], ["kernel", false]]);
  assert.equal(row.kernelPerRequest, 123);
  assert.equal(row.userCyclesPerRequest, 568);
});

test("count.mjs records partial and missing optional coverage without reporting usable counts", async () => {
  const row = await measure((p, instructionsOnly) => {
    assert.equal(instructionsOnly, false);
    return p === "kernel" ? { text: kernelInstructions, summary: countSummary(10) } : { text: [
      userInstructions,
      "CPU1,5678,,cycles:u,app.scope,60000,8.00,",
      "CPU1,1200,,cycles:k,app.scope,60000,100.00,",
      "CPU1,87,,L1-icache-load-misses [cpu],app.scope,60000,,",
    ].join("\n"), summary: countSummary(10) };
  }, assert.fail);
  assert.equal(row.userCyclesPerRequest, null);
  assert.equal(row.kernelCyclesPerRequest, 120);
  assert.equal(row.userL1iMissesPerRequest, null);
  assert.equal(row.perfRunningPct["cycles:u"], 8);
  assert.equal(row.perfRunningPct["L1-icache-load-misses:u"], null);
  assert.match(row.perfDiagnostics["cycles:u"], /8% of enabled time/);
  assert.match(row.perfDiagnostics["L1-icache-load-misses:u"], /missing or invalid/);
});

test("count.mjs retries partial user instruction coverage without optional events, then rejects if still partial", async () => {
  const partial = mainText().replace("60000,100.00", "60000,12.50");
  const warnings = [];
  const calls = [];
  const collect = (p, instructionsOnly) => {
    calls.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(10) };
    return { text: instructionsOnly ? userInstructions : partial, summary: countSummary(instructionsOnly ? 10 : 20) };
  };
  const row = await measure(collect, (message) => warnings.push(message));
  assert.deepEqual(calls, [["main", false], ["main", true], ["kernel", false]]);
  assert.equal(row.requests, 10);
  assert.equal(row.failed, 0);
  assert.equal(row.userPerRequest, 1235);
  assert.equal(row.kernelPerRequest, 123);
  assert.equal(row.perfRunningPct["instructions:u"], 100);
  assert.equal(warnings.length, 1);
  assert.match(warnings[0], /instructions:u: perf ran 12\.5% .*retrying with instructions only/);
  const after = [];
  await assert.rejects(
    measure((p, instructionsOnly) => { after.push([p, instructionsOnly]); return { text: instructionsOnly ? partial.split("\n")[1] : partial, summary: countSummary(10) }; }, () => {}),
    /instructions-only perf failed: instructions:u: perf ran 12\.5%/,
  );
  // A failed main pass leaves the kernel pass unrun.
  assert.deepEqual(after, [["main", false], ["main", true]]);
});

test("count.mjs does not retry away failures in the first load", async () => {
  const partial = mainText().replace("60000,100.00", "60000,12.50");
  for (const [failed, checksFailed] of [[9, 9], [0, 2]]) {
    const attempts = [];
    await assert.rejects(measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      return {
        text: instructionsOnly ? userInstructions : partial,
        summary: instructionsOnly ? countSummary(5000) : countSummary(5000, failed, checksFailed),
      };
    }, assert.fail), new RegExp(`first load had ${failed} HTTP request failures and ${checksFailed} failed status checks`));
    assert.deepEqual(attempts, [["main", false]]);
  }
});

test("count.mjs does not retry the kernel pass: an unusable kernel instructions count or failures in its load reject the count", async () => {
  for (const [kernel, error] of [
    [{ text: kernelInstructions.replace("60000,100.00", "60000,50.00"), summary: countSummary(10) }, /kernel instructions' perf failed: instructions:k: perf ran 50%/],
    [{ text: "", error: "perf did not count the full load: no answer", summary: countSummary(10) }, /kernel instructions' perf failed: perf did not count the full load: no answer/],
    // A load that ran is whole before its counts are read.
    [{ text: kernelInstructions, summary: countSummary(0) }, /kernel instructions' load is not whole: 0 requests, not 10/],
    [{ text: "", error: "perf did not count the full load: exit 1", summary: countSummary(10, 3, 0) }, /kernel instructions' load had 3 HTTP request failures and 0 failed status checks/],
  ]) {
    const attempts = [];
    await assert.rejects(measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      return p === "main" ? { text: mainText(), summary: countSummary(10) } : kernel;
    }, assert.fail), error);
    assert.deepEqual(attempts, [["main", false], ["kernel", false]]);
  }
});

test("a count is returned only when both loads are whole: as many requests as the count makes, none failed in the kernel load, a status check a request, every total given", async () => {
  const run = (/** @type {any} */ main, /** @type {any} */ kernel, expected = { requests: 10 }) => measure((p) => (p === "main" ? { text: mainText(), summary: main } : { text: kernelInstructions, summary: kernel }), assert.fail, expected);
  // Both whole: the row.
  assert.equal((await run(countSummary(10), countSummary(10))).kernelPerRequest, 123);
  for (const [main, kernel, why] of [
    // 4,999 requests in the kernel load, with or without failures, where the first load made 5,000.
    [countSummary(5000), countSummary(4999), /kernel instructions' load is not whole: 4999 requests, not 5000/],
    [countSummary(5000), countSummary(4999, 3, 3), /kernel instructions' load is not whole: 4999 requests, not 5000/],
    // Failures in a whole kernel load: its count is not kept.
    [countSummary(5000), countSummary(5000, 2, 0), /kernel instructions' load had 2 HTTP request failures and 0 failed status checks across 5000 requests, so its count is not kept/],
    [countSummary(5000), countSummary(5000, 0, 1), /kernel instructions' load had 0 HTTP request failures and 1 failed status checks/],
    // The first load short of the count's requests.
    [countSummary(4999), countSummary(5000), /first load is not whole: 4999 requests, not 5000/],
    // A total missing or not a whole number, or checks that do not add up to the requests.
    [countSummary(5000), { metrics: { http_reqs: { count: 5000 }, checks: { passes: 5000, fails: 0 } } }, /kernel instructions' load is not whole: its k6 summary gives no failed/],
    [{ metrics: { http_reqs: { count: 5000 }, http_req_failed: { passes: 0 }, checks: { fails: 0 } } }, countSummary(5000), /first load is not whole: its k6 summary gives no checksPassed/],
    [countSummary(5000), { metrics: { http_reqs: { count: 5000 }, http_req_failed: { passes: "0" }, checks: { passes: 5000, fails: 0 } } }, /kernel instructions' load is not whole: its k6 summary gives no failed/],
    [countSummary(5000), { metrics: { http_reqs: { count: 5000 }, http_req_failed: { passes: 0 }, checks: { passes: 4000, fails: 0 } } }, /kernel instructions' load is not whole: 4000 passed and 0 failed status checks across 5000 requests/],
  ]) await assert.rejects(run(main, kernel, { requests: 5000 }), why);
  // Without an expected count, the kernel load must still match the first load's requests.
  await assert.rejects(run(countSummary(10), countSummary(9), {}), /kernel instructions' load is not whole: 9 requests, not 10/);
});

test("a first load whose status checks failed where its requests did not is not kept, since its row records only the requests", async () => {
  const run = (/** @type {any} */ main) => measure((p) => (p === "main" ? { text: mainText(), summary: main } : { text: kernelInstructions, summary: countSummary(5000) }), assert.fail, { requests: 5000 });
  for (const [failed, checksFailed] of [[0, 1], [0, 5000], [2, 3]]) {
    await assert.rejects(run(countSummary(5000, failed, checksFailed)), new RegExp(`^Error: the first load had ${checksFailed} failed status checks where ${failed} of its 5000 requests failed, so its count is not kept$`), `${failed}/${checksFailed}`);
  }
  // The controls: no failure, and failures each of which is a failed request, are recorded in the row as before.
  assert.equal((await run(countSummary(5000))).failed, 0);
  assert.equal((await run(countSummary(5000, 2, 2))).failed, 2);
});

test("a first load that ran is whole before it is repeated: a counter error does not buy a load short of its requests a repeat", async () => {
  // 4,999 requests, no failures, and user instructions crowded out: refused, not repeated.
  const partial = mainText().replace("60000,100.00", "60000,12.50");
  const attempts = [];
  await assert.rejects(measure((p, instructionsOnly) => {
    attempts.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(5000) };
    return instructionsOnly ? { text: userInstructions, summary: countSummary(5000) } : { text: partial, summary: countSummary(4999) };
  }, () => {}, { requests: 5000 }), /first load is not whole: 4999 requests, not 5000/);
  assert.deepEqual(attempts, [["main", false]]);
  // A repeat that ran is whole too.
  const repeated = [];
  await assert.rejects(measure((p, instructionsOnly) => {
    repeated.push([p, instructionsOnly]);
    return { text: instructionsOnly ? userInstructions : partial, summary: countSummary(instructionsOnly ? 4999 : 5000) };
  }, () => {}, { requests: 5000 }), /first load's repeat is not whole: 4999 requests, not 5000/);
  assert.deepEqual(repeated, [["main", false], ["main", true]]);
  // The control: a whole first load with the same counter error is repeated and kept.
  const kept = [];
  const row = await measure((p, instructionsOnly) => {
    kept.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(5000) };
    return { text: instructionsOnly ? userInstructions : partial, summary: countSummary(5000) };
  }, () => {}, { requests: 5000 });
  assert.deepEqual(kept, [["main", false], ["main", true], ["kernel", false]]);
  assert.equal(row.requests, 5000);
});

test("a perf not seen to end stops the count at once: no retry, no next pass, and an UnconfirmedPerf the caller stops the host for", async () => {
  const noAnswer = { text: "", error: "perf did not count the full load: no answer", unconfirmed: true, summary: countSummary(10) };
  for (const [stuck, calls, retried] of [
    [(p, i) => p === "main" && !i, [["main", false]], false],
    // In the repeat of the first load, after a fault the retry is for.
    [(p, i) => p === "main" && i, [["main", false], ["main", true]], true],
    [(p) => p === "kernel", [["main", false], ["kernel", false]], false],
  ]) {
    const attempts = [];
    const warnings = [];
    await assert.rejects(measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      if (stuck(p, instructionsOnly)) return noAnswer;
      // The first try of the first load has unusable user instructions, so a repeat would follow.
      if (p === "main" && !instructionsOnly && retried) return { text: mainText().replace("60000,100.00", "60000,12.50"), summary: countSummary(10) };
      return p === "main" ? { text: instructionsOnly ? userInstructions : mainText(), summary: countSummary(10) } : { text: kernelInstructions, summary: countSummary(10) };
    }, (m) => warnings.push(m)), (e) => e instanceof UnconfirmedPerf && /no answer; no further count runs on this host/.test(e.message));
    assert.deepEqual(attempts, calls);
  }
  // A collect that throws it (count.mjs's, whose perf did not exit even when killed) stops the count the same way.
  const thrown = [];
  await assert.rejects(measure((p, i) => { thrown.push([p, i]); throw new UnconfirmedPerf("perf did not count the full load: no answer"); }, assert.fail), UnconfirmedPerf);
  assert.deepEqual(thrown, [["main", false]]);
});

test("count.mjs falls back to user instructions when an optional event makes perf abort before any load ran", async () => {
  for (const summary of [undefined, countSummary(0)]) {
    const attempts = [];
    const warnings = [];
    const row = await measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      if (p === "kernel") return { text: kernelInstructions, summary: countSummary(10) };
      return instructionsOnly
        ? { text: userInstructions, summary: countSummary(10) }
        : { text: "", error: "event syntax error: L1-icache-load-misses:u", ranLoad: false, summary };
    }, (message) => warnings.push(message));
    assert.deepEqual(attempts, [["main", false], ["main", true], ["kernel", false]]);
    assert.deepEqual(warnings, ["event syntax error: L1-icache-load-misses:u; retrying with instructions only"]);
    assert.equal(row.userPerRequest, 1235);
    assert.equal(row.kernelPerRequest, 123);
    assert.equal(row.userCyclesPerRequest, null);
    assert.equal(row.perfDiagnostics["cycles:u"], "no perf row");
  }
  // A collect that says no load ran with no error of its own still fails that attempt, and is repeated.
  const attempts = [];
  const row = await measure((p, instructionsOnly) => {
    attempts.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(10) };
    return instructionsOnly ? { text: userInstructions, summary: countSummary(10) } : { text: mainText(), ranLoad: false };
  }, () => {});
  assert.deepEqual(attempts, [["main", false], ["main", true], ["kernel", false]]);
  assert.equal(row.userPerRequest, 1235);
});

test("the probe refuses a set perf cannot count or does not answer for, and notes main's whole set the count falls back from", () => {
  // Constructed rows a CPU (-A, no cgroup), with the cache name captured on perf 6.8.12.
  const shown = (/** @type {string} */ e) => (e === "L1-icache-load-misses:u" ? "L1-icache-load-misses [cpu]" : e);
  const counted = (names) => ({ status: 0, signal: null, stdout: names.map((e) => `CPU1,1000,,${shown(e)},1000000,100.00,,`).join("\n"), stderr: "" });
  for (const names of PROBE_SETS) assert.deepEqual(probeVerdict(names, counted(names)), { refuse: null, note: null });
  // A required event not counted (a counter the VM does not expose still exits 0), a nonzero exit, no answer.
  assert.match(probeVerdict(["instructions:k"], { status: 0, stdout: "CPU1,<not supported>,,instructions:k,0,100.00,,", stderr: "" }).refuse, /gave no count for instructions:k/);
  assert.match(probeVerdict(["instructions:u"], { status: 1, stdout: "", stderr: "perf_event_open failed" }).refuse, /exited 1: perf_event_open failed/);
  assert.match(probeVerdict(["instructions:u"], { status: null, signal: "SIGKILL", stdout: "", stderr: "", error: "did not finish within 30 s" }).refuse, /did not finish within 30 s/);
  // An optional event of main's whole set may be unusable, as in a count.
  const main = passEvents("main");
  assert.deepEqual(probeVerdict(main, { status: 0, stdout: "CPU1,1000,,instructions:u,1,100.00,,\nCPU1,<not supported>,,cycles:k,0,100.00,,", stderr: "" }), { refuse: null, note: null });
  // main's whole set failing by itself is what the count repeats its first load for; one that
  // did not answer within its bound is refused, as any set is.
  const failed = probeVerdict(main, { status: 129, stdout: "", stderr: "event syntax error: 'L1-icache-load-misses:u'" });
  assert.equal(failed.refuse, null);
  assert.match(failed.note, /exited 129: event syntax error.*the count goes on with the events it reads, and repeats its first load with instructions:u alone where that is unusable/);
  assert.match(probeVerdict(main, { status: null, stdout: "", stderr: "", error: "no answer: it did not finish within 30 s" }).refuse, /no answer/);
});

test("the probe reads each CPU's row by the names a count reads, notes for a round and refuses for count-pairs.mjs an event a count would not read (#2232)", () => {
  // perf 6.8.12's probe output with -A on CPU 1, each set as count.mjs gives it (captured).
  const captured = {
    "instructions:u": "CPU1,9876399085,,instructions:u,1001211953,100.00,,",
    "instructions:k": "CPU1,5921134,,instructions:k,1001364859,100.00,,",
    [passEvents("main").join(",")]: [
      "CPU1,3369019072,,cycles:u,1001547691,100.00,,",
      "CPU1,10993968,,cycles:k,1001551530,100.00,,",
      "CPU1,9924163428,,instructions:u,1001541331,100.00,2.95,insn per cycle",
      "CPU1,189026,,L1-icache-load-misses [cpu],1001534115,100.00,,",
    ].join("\n"),
  };
  const out = (/** @type {string} */ stdout) => ({ status: 0, signal: null, stdout, stderr: "" });
  for (const every of [false, true]) {
    for (const names of PROBE_SETS) assert.deepEqual(probeVerdict(names, out(`${captured[names.join(",")]}\n`), every), { refuse: null, note: null }, names.join(","));
  }
  // main's whole set with its cache row under a name a count does not read (another PMU's, as perf
  // 6.8 to 6.12 print one, or perf 6.13's form, from their source; edited from the capture), or with
  // its cache event <not supported> (edited from the capture): a round's count goes on, recording no
  // L1i, so its probe notes it; count-pairs.mjs needs every event, so its probe refuses it.
  const main = passEvents("main");
  for (const [row, why] of [
    ["L1-icache-load-misses [armv8_pmuv3_0]", `printed a row for "L1-icache-load-misses [armv8_pmuv3_0]", which a count does not read as an event of the set`],
    ["cpu/L1-icache-load-misses/", `printed a row for "cpu/L1-icache-load-misses/", which a count does not read as an event of the set`],
  ]) {
    const text = captured[main.join(",")].replace("L1-icache-load-misses [cpu]", row);
    const diagnostic = `perf stat -e ${main.join(",")} ${why}; use a host whose perf prints a recognized row, or capture the probe output to check a new alias`;
    assert.deepEqual(probeVerdict(main, out(text)), { refuse: null, note: `${diagnostic}; the count goes on with the events it reads, and repeats its first load with instructions:u alone where that is unusable` }, row);
    assert.deepEqual(probeVerdict(main, out(text), true), { refuse: diagnostic, note: null }, row);
  }
  const unsupported = captured[main.join(",")].replace("CPU1,189026,,L1-icache-load-misses [cpu]", "CPU1,<not supported>,,L1-icache-load-misses [cpu]");
  assert.deepEqual(probeVerdict(main, out(unsupported)), { refuse: null, note: null });
  assert.deepEqual(probeVerdict(main, out(unsupported), true), { refuse: `perf stat -e ${main.join(",")} gave no count for L1-icache-load-misses:u: CPU 1: <not supported>`, note: null });
  // No row at all for an event the set holds, under EVERY_EVENT: refused (CPU 1's cycles:k row dropped).
  assert.match(String(probeVerdict(main, out(captured[main.join(",")].split("\n").filter((l) => !l.includes("cycles:k")).join("\n")), true).refuse), /gave no count for cycles:k: no row for it$/);
  // In v6.8 source a hybrid PMU uses "%s/%s/": a required event under that name is refused too.
  assert.match(String(probeVerdict(["instructions:u"], out("CPU1,9876399085,,cpu_core/instructions:u/,1001211953,100.00,,")).refuse), /printed a row for "cpu_core\/instructions:u\/"/);
  // A required event that did not count on one of its CPUs gave no count, naming that CPU (CPU 1's
  // row from the kernel set's probe, captured; CPU 0's edited, in the form of the <not counted>
  // rows a captured count printed, less their cgroup).
  assert.equal(probeVerdict(["instructions:k"], out("CPU0,<not counted>,,instructions:k,0,100.00,,\nCPU1,5921134,,instructions:k,1001364859,100.00,,")).refuse, "perf stat -e instructions:k gave no count for instructions:k: CPU 0: <not counted>");
  // perf's totals with no CPU column (main's whole set probed without -A, captured) are no rows a
  // count reads: instructions:u has none, a note for a round; under EVERY_EVENT the set's first
  // event, cycles:u, already has none and refuses it.
  const totals = [
    "3371703422,,cycles:u,1001713984,100.00,,",
    "11014109,,cycles:k,1001713188,100.00,,",
    "9875347976,,instructions:u,1001701573,100.00,2.93,insn per cycle",
    "175727,,L1-icache-load-misses,1001692230,100.00,,",
  ].join("\n");
  assert.match(String(probeVerdict(main, out(totals)).note), /gave no count for instructions:u: no row for it/);
  assert.match(String(probeVerdict(main, out(totals), true).refuse), /gave no count for cycles:u: no row for it$/);
  // A row with no event name is skipped, as a count skips it (perf writes a second metric of an event so in CSV; constructed).
  assert.deepEqual(probeVerdict(["instructions:u"], out(`${captured["instructions:u"]}\nCPU1,,,,,,0.50,frontend cycles idle`), true), { refuse: null, note: null });
  // The probe reads names and counts only: not one row a CPU, nor running times, which the count checks (parsePerCpuCounts).
});

test("a bounded run kills a command past its bound and gives up one that does not exit, instead of waiting it out", async () => {
  const node = (code, options) => runBounded(process.execPath, ["-e", code], options);
  const ok = await node("process.stdout.write('1000,,instructions:u,1,100.00,,')");
  assert.deepEqual([ok.status, ok.answered, ok.cleanup, ok.error, ok.stdout], [0, true, "confirmed", undefined, "1000,,instructions:u,1,100.00,,"]);
  const slow = await node("setTimeout(() => {}, 60000)", { timeoutMs: 200, graceMs: 5000 });
  assert.equal(slow.answered, true);
  assert.equal(slow.cleanup, "confirmed");
  assert.match(slow.error, /did not finish within 0\.2 s/);
  // A process that a kill does not end (here: one whose kill is never delivered) is given up after
  // the grace, with no answer, and the run settles.
  const started = Date.now();
  const signalled = [];
  const stuck = await runBounded("stuck", [], { timeoutMs: 100, graceMs: 100, group: true, signalGroup: (pid, signal) => signalled.push([pid, signal]), start: () => {
    const child = /** @type {any} */ (new EventEmitter());
    Object.assign(child, { pid: 4242, kill: () => true, unref: () => {}, stdout: null, stderr: null });
    return child;
  } });
  assert.equal(stuck.answered, false);
  assert.equal(stuck.cleanup, "unconfirmed");
  assert.match(stuck.error, /no answer: it did not finish within 0\.1 s and had not exited 0\.1 s after it was killed/);
  // Its group was killed while its leader was not reaped.
  assert.deepEqual(signalled, [[4242, "SIGKILL"]]);
  assert.ok(Date.now() - started < 5000);
  // Unconfirmed cleanup refuses the probe, main's whole set included.
  assert.match(probeVerdict(passEvents("main"), stuck).refuse, /no answer/);
  const missing = await runBounded("no-such-perf-command-i2151", []);
  assert.ok(missing.error, "a command that cannot start is an error, not a count");
  assert.equal(missing.cleanup, "confirmed");
});

test("a bounded run never signals a group whose leader was reaped, and gives up output a process it started holds open as cleanup unconfirmed", async () => {
  // The leader exits (reaped) at once while something it started holds its output: no group signal
  // at the bound, nor ever, and the run settles a grace after the exit, cleanup unconfirmed.
  const signalled = [];
  const started = Date.now();
  const held = await runBounded("leader", [], { timeoutMs: 150, graceMs: 300, group: true, signalGroup: (pid, signal) => signalled.push([pid, signal]), start: () => {
    const child = /** @type {any} */ (new EventEmitter());
    Object.assign(child, { pid: 4343, kill: () => assert.fail("no kill after the leader exited"), unref: () => {}, stdout: null, stderr: null });
    setTimeout(() => child.emit("exit", 0, null), 10);
    return child;
  } });
  assert.deepEqual(signalled, []);
  assert.deepEqual([held.status, held.answered, held.cleanup], [0, true, "unconfirmed"]);
  assert.match(held.error, /cleanup unconfirmed: its output stayed open 0\.3 s after it exited 0, so a process it started may still run/);
  assert.ok(Date.now() - started < 2000);
  assert.match(probeVerdict(["instructions:u"], held).refuse, /cleanup unconfirmed/);
  // A real exit's code, read once the leader is reaped, also stops the bound's signal (exitCode set, no exit event yet).
  const quiet = [];
  await runBounded("reaped", [], { timeoutMs: 50, graceMs: 50, group: true, signalGroup: (pid, signal) => quiet.push([pid, signal]), start: () => {
    const child = /** @type {any} */ (new EventEmitter());
    Object.assign(child, { pid: 4444, exitCode: 0, signalCode: null, kill: () => assert.fail("no kill"), unref: () => {}, stdout: null, stderr: null });
    return child;
  } });
  assert.deepEqual(quiet, []);
});

/**
 * Whether process `pid` is gone: no such process, or one that has exited but that its parent has
 * not reaped yet (a zombie, as in a container whose init does not reap) or is reaping now. Linux's
 * /proc says which, and elsewhere ps's process state. On Linux that is the state of the process's
 * main thread, so a process whose main thread exited while others run reads as gone; the processes
 * this is asked about are single-threaded children or Node processes, which keep theirs. The
 * process can be reaped between the signal check and the read, so a stat file that is no longer
 * there (ENOENT, or ESRCH from a read of one just gone), and a ps that finds no such process, read
 * as gone; any other failure is thrown.
 * @param {number} pid
 * @param {{ signal?: (pid: number, signal: 0) => unknown, read?: (path: string) => string, ps?: (pid: number) => { status: number | null, stdout?: string | null, stderr?: string | null, error?: Error }, platform?: string }} [steps]
 */
function processGone(pid, {
  signal = (p, s) => process.kill(p, s),
  read = (path) => readFileSync(path, "utf8"),
  ps = (p) => spawnSync("ps", ["-o", "stat=", "-p", String(p)], { encoding: "utf8" }),
  platform = process.platform,
} = {}) {
  try { signal(pid, 0); } catch (error) {
    if (error?.code === "ESRCH") return true;
    throw error;
  }
  if (platform === "linux") {
    let stat;
    try { stat = read(`/proc/${pid}/stat`); } catch (error) {
      if (error?.code === "ENOENT" || error?.code === "ESRCH") return true;
      throw error;
    }
    // The state follows the command name's closing parenthesis; the name may hold ") Z" itself.
    // Z is a zombie; X (x on old kernels) is one its parent is reaping, before its PID goes.
    return "ZXx".includes(stat[stat.lastIndexOf(")") + 2]);
  }
  const answer = ps(pid);
  if (answer.error) throw answer.error;
  const state = (answer.stdout ?? "").trim();
  // ps exits 1 and prints nothing when it finds no such process.
  if (answer.status === 1 && state === "" && (answer.stderr ?? "").trim() === "") return true;
  assert.equal(answer.status, 0, `ps -p ${pid} failed: ${answer.stderr ?? ""}`);
  return /^Z/.test(state);
}

test("a process reaped between the signal check and the stat read reads as gone, and a live one does not", () => {
  const failure = (code) => Object.assign(new Error(code), { code });
  const alive = () => true;
  const vanished = (code) => () => { throw failure(code); };
  // The race: the signal finds the zombie, its parent reaps it, then the read finds no stat file.
  assert.equal(processGone(4242, { signal: alive, read: vanished("ENOENT"), platform: "linux" }), true);
  assert.equal(processGone(4242, { signal: alive, read: vanished("ESRCH"), platform: "linux" }), true);
  // Any other read failure is not evidence the process is gone.
  assert.throws(() => processGone(4242, { signal: alive, read: vanished("EACCES"), platform: "linux" }), /EACCES/);
  // A zombie is gone; a running or sleeping process is not.
  assert.equal(processGone(4242, { signal: alive, read: () => "4242 (node) Z 1 4242 4242 0 -1", platform: "linux" }), true);
  // One its parent is reaping, between the zombie and the PID going, is gone too.
  for (const state of ["X", "x"])
    assert.equal(processGone(4242, { signal: alive, read: () => `4242 (sleep) ${state} 1 7 1 0 -1`, platform: "linux" }), true, state);
  for (const state of ["R", "S", "D"])
    assert.equal(processGone(4242, { signal: alive, read: () => `4242 (a (b) Z) ${state} 1 4242 4242 0 -1`, platform: "linux" }), false, state);
  // No such process at the signal check is gone before any read.
  assert.equal(processGone(4242, { signal: vanished("ESRCH"), read: () => assert.fail("no read"), platform: "linux" }), true);
  // A process the test may not signal still exists: that is an error, not gone.
  assert.throws(() => processGone(4242, { signal: vanished("EPERM"), read: () => assert.fail("no read"), platform: "linux" }), /EPERM/);
  // Elsewhere: ps finding no such process is gone, a zombie is gone, a running process is not, and
  // a ps that fails some other way is an error.
  assert.equal(processGone(4242, { signal: alive, ps: () => ({ status: 1, stdout: "", stderr: "" }), platform: "darwin" }), true);
  assert.equal(processGone(4242, { signal: alive, ps: () => ({ status: 0, stdout: "Z+\n" }), platform: "darwin" }), true);
  assert.equal(processGone(4242, { signal: alive, ps: () => ({ status: 0, stdout: "Ss\n" }), platform: "darwin" }), false);
  assert.throws(() => processGone(4242, { signal: alive, ps: () => ({ status: 1, stdout: "", stderr: "ps: illegal option\n" }), platform: "darwin" }), /illegal option/);
  assert.throws(() => processGone(4242, { signal: alive, ps: () => ({ status: null, error: failure("ENOENT") }), platform: "darwin" }), /ENOENT/);
});

test("a running process, read through the real /proc or ps, is not gone", { skip: process.platform === "win32" && "reads /proc or ps" }, () => {
  assert.equal(processGone(process.pid), false);
});

test("on POSIX a bounded run kills the probe's whole group at its bound, and does not wait out a descendant that holds its output after the leader exits", { skip: process.platform === "win32" && "process groups are POSIX" }, async () => {
  // A leader and the child it started, both in its group, both sleeping past the bound: both are killed.
  const killed = await runBounded(process.execPath, ["-e", "const c = require('node:child_process').spawn(process.execPath, ['-e', 'setTimeout(() => {}, 60000)'], { stdio: ['ignore', 'inherit', 'inherit'] }); console.log(c.pid); setTimeout(() => {}, 60000);"], { timeoutMs: 1000, graceMs: 3000 });
  assert.equal(killed.cleanup, "confirmed", killed.error);
  assert.equal(killed.signal, "SIGKILL");
  const descendant = Number(killed.stdout.trim());
  assert.ok(descendant > 0, killed.stdout);
  // Gone, or a zombie its new parent has not reaped yet. The run settles when the last copy of its
  // output closes, which a dying process does before it becomes a zombie, so the child is given 2 s
  // to get there: far less than the minute it would sleep if the group kill had missed it.
  // The first reading of it gone stands: a number reused after that is another process.
  const until = performance.now() + 2000;
  let gone = processGone(descendant);
  while (!gone && performance.now() < until) {
    await new Promise((done) => setTimeout(done, 10));
    gone = processGone(descendant);
  }
  assert.ok(gone, `the leader's child ${descendant} still runs 2 s after the run settled`);
  // A leader that exits 0 at once while a self-bounded child holds its stdout: given up a grace after
  // the exit, not when the child ends, and the group is not signalled after the leader was reaped.
  const started = Date.now();
  const left = await runBounded(process.execPath, ["-e", "require('node:child_process').spawn(process.execPath, ['-e', 'setTimeout(() => {}, 4000)'], { stdio: ['ignore', 'inherit', 'inherit'] }).unref(); process.exit(0);"], { timeoutMs: 500, graceMs: 1000 });
  assert.deepEqual([left.status, left.answered, left.cleanup], [0, true, "unconfirmed"]);
  assert.match(left.error, /cleanup unconfirmed/);
  assert.ok(Date.now() - started < 3500, `settled after ${Date.now() - started} ms`);
});
test("the counter rejects an unknown target before starting the benchmark", () => {
  const result = spawnSync(process.execPath, ["count.mjs", "target-test", "1", "corten", "page,typo"], {
    cwd: import.meta.dirname, encoding: "utf8",
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /unknown target "typo"; expected page or json/);
  assert.equal(result.stdout, "");
});

test("an app that serves only the JSON is in the JSON phases, cold start and count, not the pages", () => {
  const all = calls("r13", "10", ["corten"], ["http://localhost:18410"], ["aspnet-aot"]);
  const named = (/** @type {string} */ script, /** @type {string=} */ target) => all.filter(([, , s, ...rest]) => s === script && (!target || rest.at(-2) === target)).map((c) => c.join(" "));
  assert.equal(named("run-ssr.mjs", "json").length, 2, "both JSON phases");
  for (const c of [...named("run-ssr.mjs", "json"), ...named("cold-start.mjs"), ...named("count.mjs")]) assert.match(c, /corten,aspnet-aot/);
  assert.equal(named("run-ssr.mjs", "page").length, 2, "both page phases");
  for (const c of [...named("run-ssr.mjs", "page"), ...named("browser.mjs")]) assert.doesNotMatch(c, /aspnet-aot/);
});

test("a page app whose JSON is another app's is in the page phases, not the JSON ones", () => {
  const all = calls("m1", "10", ["corten", "aspnet"], ["u1", "u2"], ["aspnet-aot"], 1, ["aspnet"]);
  const json = all.filter(([, , s, ...rest]) => s === "run-ssr.mjs" && rest.at(-2) === "json").map((c) => c.join(" "));
  const page = all.filter(([, , s, ...rest]) => s === "run-ssr.mjs" && rest.at(-2) === "page").map((c) => c.join(" "));
  assert.equal(json.length, 2);
  assert.equal(page.length, 2);
  for (const c of json) assert.match(c, / corten,aspnet-aot json /);
  for (const c of page) assert.match(c, / corten,aspnet page /);
  for (const script of ["cold-start.mjs", "count.mjs", "conform.mjs"]) assert.match(all.find(([, , s]) => s === script)?.join(" ") ?? "", /corten,aspnet,aspnet-aot/, script);
  const pageOnlyUnder = (/** @type {Record<string, string>} */ env) => spawnSync(process.execPath, ["--input-type=module", "-e", 'console.log(JSON.stringify((await import("./apps.mjs")).pageOnly))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => k !== "BENCH_TIER" && k !== "BENCH_APPS")), ...env } }).stdout.trim();
  assert.equal(pageOnlyUnder({ BENCH_TIER: "matched" }), '["aspnet"]');
  assert.equal(pageOnlyUnder({}), "[]", "the defaults tier runs every page app's JSON");
});

test("quote makes one shell word of any text", { skip: spawnSync("bash", ["-c", "true"]).status !== 0 && "no bash here" }, () => {
  for (const text of ["plain", "it's", "a b", "$(echo x) \$HOME ; | & ' '' \\"]) {
    // On stdin: Windows passes a command line on to bash (WSL's) changed.
    const r = spawnSync("bash", ["-s"], { input: `printf %s ${quote(text)}`, encoding: "utf8" });
    assert.equal(r.stdout, text);
  }
});

test("the unit starts again at boot only when asked, and refuses what systemd would read itself", () => {
  const options = { description: "corten benchmark round r10", script: "/bench/round-r10.sh", log: "/bench/r10.log", hours: 11 };
  const atBoot = unit({ ...options, atBoot: true });
  assert.match(atBoot, /^Type=notify\nNotifyAccess=all\nTimeoutStartSec=60s$/m);
  assert.match(atBoot, /^ExecStart=\/usr\/bin\/flock -nxF -E 4 \/var\/lib\/corten-bench \/bin\/bash \/var\/lib\/corten-bench\/start-round\.sh \/bench\/round-r10\.sh$/m);
  assert.match(atBoot, /^StandardOutput=append:\/bench\/r10\.log$/m);
  assert.match(atBoot, /^WantedBy=multi-user\.target$/m);
  assert.match(atBoot, /^RuntimeMaxSec=39600$/m);
  assert.throws(() => unit({ ...options, hours: 0, atBoot: true }));
  assert.doesNotMatch(unit({ ...options, atBoot: false }), /WantedBy/);
  assert.throws(() => unit({ ...options, script: "/bench/%n.sh", atBoot: true }));
  assert.throws(() => unit({ ...options, log: "/bench/a\nExecStart=/bin/sh", atBoot: true }));
});

test("a matched-tier round is m<n>, and m<n> is the matched tier's alone, so the trend's r<n> never mix", () => {
  for (const round of ["m1", "m12"]) assert.equal(roundNameError(round, "matched", { full: true }), null, round);
  for (const round of ["r17", "ab1", "m", "m1x"]) assert.match(String(roundNameError(round, "matched", { full: true })), /is named m<n>/, round);
  for (const round of ["r17", "aot2", "conform2", "p1"]) assert.equal(roundNameError(round, "defaults", { full: true }), null, round);
  assert.match(String(roundNameError("m3", "defaults", { full: true })), /BENCH_TIER=matched/);
  // A step run on its own may write a matched matrix under another name, never into r<n>.
  assert.equal(roundNameError("conform-matched1", "matched"), null);
  assert.match(String(roundNameError("r16", "matched")), /is named m<n>/);
  assert.match(String(roundNameError("m3", "defaults")), /BENCH_TIER=matched/);
});

/** apps.mjs's exports under an environment, from a fresh process. @param {Record<string, string>} env */
const appsUnder = (env) => {
  const r = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); console.log(JSON.stringify({ apps: Object.keys(a.apps), tierApps: Object.keys(a.tierApps), tierEnv: a.tierEnv, run: a.runArgs("corten", a.allApps.corten, "api", "/f") }))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => k !== "BENCH_TIER" && k !== "BENCH_APPS")), ...env } });
  return { status: r.status, stderr: r.stderr, ...(r.status === 0 ? JSON.parse(r.stdout) : {}) };
};

test("the matched tier starts its apps with the profile and only its apps; the defaults tier is as before", () => {
  const defaults = appsUnder({});
  assert.equal(defaults.status, 0, defaults.stderr);
  assert.deepEqual(defaults.tierEnv, []);
  assert.ok(!defaults.run.some((/** @type {string} */ a) => /^(PROFILE|MAX_CONNECTIONS)=/.test(a)), "no profile in the defaults tier");
  assert.equal(defaults.apps.length, Object.keys(apps).length);
  const matched = appsUnder({ BENCH_TIER: "matched" });
  assert.equal(matched.status, 0, matched.stderr);
  assert.deepEqual(matched.tierEnv, ["-e", "PROFILE=matched", "-e", "MAX_CONNECTIONS=1000"]);
  const run = matched.run;
  assert.ok(run.indexOf("PROFILE=matched") > 0 && run.indexOf("PROFILE=matched") < run.indexOf("cb-corten"), "set before the image");
  for (const name of ["corten", "axum-maud"]) assert.ok(matched.tierApps.includes(name), name);
  assert.deepEqual(matched.apps, matched.tierApps);
  assert.ok(matched.tierApps.every((/** @type {string} */ n) => /** @type {{ matched?: boolean }} */ (apps[/** @type {keyof typeof apps} */ (n)]).matched), "only the tier's apps");
  assert.deepEqual(appsUnder({ BENCH_TIER: "matched", BENCH_APPS: "axum-maud,corten" }).apps, ["corten", "axum-maud"]);
  assert.match(appsUnder({ BENCH_TIER: "matched", BENCH_APPS: "corten,gin" }).stderr, /names gin, which is not in the matched tier/);
  assert.match(appsUnder({ BENCH_TIER: "fast" }).stderr, /BENCH_TIER is defaults or matched/);
});

test("an app whose config is fixed at build runs its own image in the matched tier, built with the profile", async () => {
  const under = (/** @type {Record<string, string>} */ env) => {
    const r = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); console.log(JSON.stringify({ image: a.tierApps.nextjs.image, run: a.runArgs("nextjs", a.tierApps.nextjs, "api", "/f").at(-1), build: a.buildArgs("nextjs", a.tier), other: a.buildArgs("axum-maud", a.tier) }))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => k !== "BENCH_TIER" && k !== "BENCH_APPS")), ...env } });
    assert.equal(r.status, 0, r.stderr);
    return JSON.parse(r.stdout);
  };
  const defaults = under({});
  assert.equal(defaults.image, "cb-nextjs");
  assert.deepEqual(defaults.build, ["build", "-q", "-t", "cb-nextjs", "bench/fullstack/apps/nextjs"]);
  const matched = under({ BENCH_TIER: "matched" });
  assert.equal(matched.image, "cb-nextjs-matched");
  assert.equal(matched.run, "cb-nextjs-matched");
  assert.deepEqual(matched.build, ["build", "-q", "--build-arg", "PROFILE=matched", "-t", "cb-nextjs-matched", "bench/fullstack/apps/nextjs"]);
  assert.deepEqual(matched.other, ["build", "-q", "-t", "cb-axum-maud", "bench/fullstack/apps/axum-maud"], "an app without a matched image builds as before");
  const corten = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); a.buildArgs("corten", "matched")'], { cwd: import.meta.dirname, encoding: "utf8" });
  assert.match(corten.stderr, /examples\/card-market's, not built by buildArgs/);
});

test("run-all.mjs runs from one step through another, and the browser suite stops before the builds", () => {
  assert.deepEqual(stepsUntil(browserSuite.from, browserSuite.until).steps, ["browser"]);
  const droplet = readFileSync(new URL("./droplet.mjs", import.meta.url), "utf8");
  assert.match(droplet, /browser: `[^`]*node run-all\.mjs \$\{round\} 10 \$\{browserSuite\.from\} \$\{browserSuite\.until\};/);
  assert.deepEqual(stepsUntil("browser", "browser"), { steps: ["browser"], error: null });
  assert.deepEqual(stepsUntil("cold-start", steps.at(-1) ?? "").steps, steps);
  assert.deepEqual(stepsUntil("count", "conform").steps, ["count", "conform"]);
  assert.match(stepsUntil("build", "browser").error ?? "", /until \(browser\) comes before from \(build\)/);
  assert.match(stepsUntil("browser", "nope").error ?? "", /must each be one of/);
});

test("a round that serves items refuses a missing, empty or itemless fixture, and the live suite needs none", () => {
  const good = JSON.stringify({ item_1: { id: "item_1" } });
  for (const suite of ["fullstack", "browser", "harden"]) {
    assert.match(fixtureError(suite, null) ?? "", /is missing: an? [\w-]+ round serves its items from it.*Copy one from a checkout that has it/);
    for (const bad of ["", "{", "[]", "null", JSON.stringify({ item_2: {} })]) assert.match(fixtureError(suite, bad) ?? "", /empty, not JSON or has no item_1/, bad);
    assert.equal(fixtureError(suite, good), null);
  }
  assert.equal(fixtureError("live", null), null);
});
