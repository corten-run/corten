// Tests for round.mjs: node --test bench/fullstack/round.test.mjs (npm run check runs it).
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";
import { chmodSync, closeSync, copyFileSync, cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, readlinkSync, renameSync, rmdirSync, rmSync, symlinkSync, writeFileSync, writeSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { test } from "node:test";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { allApps as apps } from "./apps.mjs";
import { hasPendingBuild, standaloneBrowserCommand, takeBuildCustody } from "./build-custody.mjs";
import { admitCount, beginCount, checkCountCollection, countFinish, countIdentity, readCount } from "./count-admission.mjs";
import "./round-count-checks.mjs";
import { maxPasses } from "./passes.mjs";
import { importClosure } from "./round-build-checks.mjs";
import { roundsIn } from "./trend.mjs";
import { appendLine, browserSuite, buildBudgetMinutes, buildStep, buildsLeft, calls, clearAfterCustody, compiledFirst, countHalt, countProgressSnapshot, countRestartError, fenceResumeLog, fixtureError, fullstackHours, hostOnlyFile, hoursFor, launchGuard, launchLock, mayStart, outputReleaseMs, ownsLaunch, quote, relaunchCustody, relaunchError, releaseLaunch, resumeAt, roundNameError, roundOutputTarArgs, runSteps, snapshotsEnded, startMinutes, startSettled, startUnit, steps, stepsUntil, superviseCall, takeLaunch, unit, unitSnapshot, uploadedSourceDirty } from "./round.mjs";
import { PENDING_DIRECT_BUILD, noPendingDirectBuild } from "./round.mjs";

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

test("a build.mjs that exits with an ordinary error skips that app's results and goes on", async () => {
  const { log } = await runBuilds([], { corten: { code: 2 } });
  assert.deepEqual(log.filter((l) => l.startsWith("skip") || l === "reset"), [
    "skip build: build.mjs exited with 2 for corten, so its results may be missing; the next app's build goes on", "reset",
  ]);
  assert.equal(log.filter((l) => l.startsWith("call")).length, 4);
});

test("a build with unconfirmed container cleanup stops before reset and the next app", async () => {
  const all = calls("r13", "1", ["corten", "gin"], ["u1", "u2"], ["django"]);
  for (const [stopped, code, cause] of /** @type {const} */ ([
    [null, 4, "build.mjs stopped on unresolved custody for corten"],
    [null, null, "build.mjs was killed by a signal before container cleanup was confirmed for corten"],
    ["build.mjs ran past 90 minutes", 0, "build.mjs ran past 90 minutes before container cleanup was confirmed for corten"],
  ])) {
    const log = [];
    await assert.rejects(buildStep(all, [], {
      minutes: () => 0,
      call: async (_limit, args) => { log.push(`call ${args.at(-1)}`); return { stopped, code }; },
      progress: (what) => log.push(what),
      skip: (_step, why) => log.push(why),
      reset: () => assert.fail("unknown build cleanup is not a clean slate"),
    }), { message: cause });
    assert.deepEqual(log, ["build corten", "call corten",
      `${cause}, so the round stops here and nothing more runs on this host`]);
  }
});

test("an unattended build deadline remains a custody halt even if the worker exits zero", async () => {
  const all = calls("r13", "1", ["corten", "gin"], ["u1", "u2"]);
  const child = fakeChild(), log = [];
  await assert.rejects(buildStep(all, [], {
    minutes: () => 0,
    call: async (_limit, args) => {
      log.push(`call ${args.at(-1)}`);
      return superviseCall(/** @type {any} */ (child), {
        label: "build.mjs", limitMs: 0, idleMs: Infinity, tickMs: 10, graceMs: 500, releaseMs: 20,
        write: () => {},
        signalGroup: (_pid, signal) => {
          log.push(signal);
          setImmediate(() => {
            child.exitCode = 0;
            child.emit("exit", 0, null);
            child.emit("close", 0, null);
          });
        },
      });
    },
    progress: (what) => log.push(what),
    skip: (_step, why) => log.push(why),
    reset: () => assert.fail("a stopped Docker client is not a clean slate"),
  }), /before container cleanup was confirmed for corten/);
  assert.deepEqual(log.slice(0, 3), ["build corten", "call corten", "SIGTERM"]);
  assert.equal(log.length, 4);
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

test("a build left running after its stop ends the round and records why", async () => {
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
  const unfinishedBuild = `t boot\nt start build ${boot}\nt build corten\n`;
  for (const tail of ["", "t failed\n"]) {
    assert.match(relaunchError(answer(unfinishedBuild + tail)) ?? "", /stopped in its build step.*Docker build containers may still run/);
  }
  assert.match(relaunchError(answer(unfinishedBuild, "")) ?? "", /boot ID and progress journals could not be read/);
  assert.match(relaunchError(answer("t boot\nt start build\nt build corten\n")) ?? "", /build step's start recorded no boot ID/);
  assert.match(relaunchError(answer(unfinishedBuild + "t end build")) ?? "", /line cut short/);
  assert.equal(relaunchError(answer(unfinishedBuild, other)), null);
  assert.equal(relaunchError(answer(unfinishedBuild + "t end build\nt start summary\n")), null);
  assert.equal(relaunchError(answer("")), null);
  assert.equal(relaunchError(answer(null)), null);
  // An answer that is not relaunchCustody's leaves the file's content unknown: refused.
  const good = Buffer.from(unfinished).toString("base64"), row = `results-r1.progress ${good}`;
  assert.match(relaunchError(envelope(["results-r1.progress ", `results-r2.progress ${good}`])) ?? "", /results-r2\.progress:/);
  for (const bad of ["", boot, `${boot}\n`, envelope(["something"]), envelope(["results-r1.progress !!!"]), envelope([`${row}x`]), envelope([row, row]), envelope([row, "results-r0.progress "]), envelope([row]).replace("end progress\n", ""), envelope(["results-r1.progress /w=="])]) {
    assert.match(relaunchError(bad) ?? "", /could not be read/, JSON.stringify(bad));
  }
});

// systemctl as relaunchCustody, startUnit and the former launcher call it, answering from FAKE_* variables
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
  '  enable) if [ -n "$FAKE_LOG_AT_ENABLE" ]; then cp "$FAKE_REMOTE/bench/bench/fullstack/results-r1.log" "$FAKE_LOG_AT_ENABLE"; fi ;;',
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
    const unfinishedBuild = `t start build ${boot}\nt build corten\n`;
    writeFileSync(peer, unfinishedBuild);
    const build = sh(start);
    assert.equal(build.status, 4, build.stderr);
    assert.match(build.stderr, /results-r2\.progress:.*Docker build containers may still run/);
    assert.ok(!existsSync(ready) && !existsSync(started));
    assert.equal(readFileSync(peer, "utf8"), unfinishedBuild);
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
    assert.match(second.stderr, /is held \(launch-a\): another launcher is active on this host/);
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
    const run = (/** @type {Record<string, string>} */ fake, token = "launch-a", /** @type {string | undefined} */ resumeLog = undefined) => {
      rmSync(log, { force: true });
      const script = [
        ...(resumeLog ? [fenceResumeLog(lock, token, resumeLog), "systemctl enable --quiet corten-bench-r1"] : []),
        startUnit(lock, token, "corten-bench-r1"),
      ].join("\n");
      const r = spawnSync("bash", ["-c", script], { encoding: "utf8", env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, FAKE_SYSTEMCTL_LOG: log, ...fake } });
      return { ...r, settled: startSettled(r.stdout), calls: existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : [] };
    };
    const resume = join(root, "old log with spaces");
    writeFileSync(resume, "all done\n");
    const unowned = run({}, "different-launch", resume);
    assert.equal(unowned.status, 4);
    assert.deepEqual(unowned.calls, []);
    assert.equal(readFileSync(resume, "utf8"), "all done\n");
    const unwritable = run({}, "launch-a", root);
    assert.equal(unwritable.status, 4);
    assert.equal(unwritable.settled, false);
    assert.deepEqual(unwritable.calls, []);
    writeFileSync(join(bin, "sync"), "#!/bin/sh\nexit 1\n", { mode: 0o755 });
    const unsynced = run({}, "launch-a", resume);
    assert.equal(unsynced.status, 4);
    assert.equal(unsynced.settled, false);
    assert.deepEqual(unsynced.calls, []);
    assert.equal(readFileSync(resume, "utf8"), "all done\n\n--- corten-bench standalone resume ---\n");
    writeFileSync(join(bin, "sync"), '#!/bin/sh\nrm -- "$FAKE_LAUNCH_LOCK" && ln -s replacement "$FAKE_LAUNCH_LOCK"\n');
    const replaced = run({ FAKE_LAUNCH_LOCK: lock }, "launch-a", resume);
    assert.equal(replaced.status, 4);
    assert.equal(replaced.settled, false);
    assert.deepEqual(replaced.calls, []);
    assert.equal(readlinkSync(lock), "replacement");
    rmSync(lock);
    symlinkSync("launch-a", lock);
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

test("unattended builds cannot continue on an exit alone after the worker accepted custody", { skip: process.platform !== "linux" && "an unattended round runs on Linux only" }, () => {
  const bench = resolve(import.meta.dirname, "..");
  const root = mkdtempSync(join(tmpdir(), "run-all-build-ack-"));
  try {
    const checkout = join(root, "checkout"), copy = join(checkout, "bench");
    for (const file of importClosure(join(import.meta.dirname, "run-all.mjs"))) {
      const destination = join(copy, relative(bench, file));
      mkdirSync(dirname(destination), { recursive: true });
      copyFileSync(file, destination);
    }
    const here = join(copy, "fullstack"), trace = join(root, "trace");
    writeFileSync(join(root, "docker"), "#!/bin/sh\nprintf 'docker %s\\n' \"$*\" >> \"$TRACE\"\n", { mode: 0o700 });
    writeFileSync(join(here, "summarize.mjs"), 'console.log("finished test summary")');
    writeFileSync(join(here, "build.mjs"), `
import { appendFileSync } from "node:fs";
import { acceptBuild } from "./build-custody.mjs";
const [, , round, app] = process.argv;
const finish = acceptBuild(${JSON.stringify(checkout)}, round, app);
appendFileSync(process.env.TRACE, "accepted " + app + "\\n");
if (process.env.CONFIRM === "yes") finish();
process.exit(1);
`);
    const run = (round, confirm) => spawnSync(process.execPath, [join(here, "run-all.mjs"), round, "10", "build", "build", "--unattended"], {
      cwd: here, encoding: "utf8", timeout: 20_000,
      env: { PATH: `${root}:${dirname(process.execPath)}`, TRACE: trace, HOME: root, TMPDIR: root, CONFIRM: confirm,
        BENCH_APP_CPUS: "1", BENCH_APPS: "corten,gin", BENCH_API_CONTAINER: "fixture-api" },
    });
    const clean = run("r2", "yes");
    assert.equal(clean.status, 0, clean.stdout + clean.stderr);
    assert.match(clean.stdout, /finished test summary/);
    assert.equal(readFileSync(trace, "utf8").split("\n").filter(line => line.startsWith("accepted ")).length, 2);
    writeFileSync(trace, "");
    const child = run("r1", "no");
    assert.equal(child.status, 1, child.stdout + child.stderr);
    assert.match(child.stdout, /build custody was not confirmed by the worker/);
    assert.doesNotMatch(child.stdout, /finished test summary/);
    const calls = readFileSync(trace, "utf8").trim().split("\n");
    assert.equal(calls.filter(line => line.startsWith("accepted ")).length, 1);
    assert.match(calls.at(-1) ?? "", /^accepted /, "no Docker reset or new build after unconfirmed custody");
    assert.match(readFileSync(join(here, "results-r1.progress"), "utf8"), / failed\n$/);
    const boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
    assert.match(readdirSync(`${checkout}.fullstack-custody-${boot}`).join("\n"), /^build-[a-f0-9-]{36}\.used$/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a pending rebuild note blocks checkout custody even without a direct build marker", () => {
  const root = mkdtempSync(join(tmpdir(), "rebuild-pending-test-"));
  try {
    const note = join(root, ".docker-rebuild-other.pending.json");
    mkdirSync(join(root, ".rebuild-save-leftover"));
    assert.equal(hasPendingBuild(root), false, "a result staging directory is not a mutation receipt");
    writeFileSync(note, "{");
    assert.equal(hasPendingBuild(root), true, "even a torn note must prevent reset");
    rmSync(note);
    assert.equal(hasPendingBuild(root), false);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test("an unattended build restart requires a changed boot and no unresolved build custody", { skip: process.platform !== "linux" && "an unattended round runs on Linux only" }, () => {
  const bench = resolve(import.meta.dirname, "..");
  const root = mkdtempSync(join(tmpdir(), "run-all-build-restart-"));
  try {
    const copy = join(root, "bench");
    for (const file of importClosure(join(import.meta.dirname, "run-all.mjs"))) {
      const destination = join(copy, relative(bench, file));
      mkdirSync(dirname(destination), { recursive: true });
      copyFileSync(file, destination);
    }
    const here = join(copy, "fullstack"), marker = join(root, "docker-calls");
    writeFileSync(join(root, "docker"), "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$DOCKER_CALLS\"\n", { mode: 0o700 });
    writeFileSync(join(here, "summarize.mjs"), 'console.log("finished test summary")');
    const rebuilt = join(root, "rebuilt");
    writeFileSync(join(here, "build.mjs"), `import { writeFileSync } from "node:fs"; writeFileSync(${JSON.stringify(rebuilt)}, "built again");`);
    const boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();
    const other = boot === "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee" ? "bbbbbbbb-bbbb-4ccc-8ddd-eeeeeeeeeeee" : "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const progressFile = join(here, "results-r1.progress");
    const pending = join(here, "results", "r1", PENDING_DIRECT_BUILD);
    mkdirSync(dirname(pending), { recursive: true });
    const builderNote = join(here, "results", ".docker-rebuild-r1.pending.json");
    for (const [first, direct, rebuild] of [[boot, false, false], [other, true, false], [other, false, true], [other, false, false]]) {
      if (direct) writeFileSync(pending, "");
      if (rebuild) writeFileSync(builderNote, '{"schema":"docker-rebuild-pending/v1"}');
      const original = direct ? "t boot\nt start bui" : `t boot\nt start build ${first}\nt build corten\n`;
      writeFileSync(progressFile, original);
      const run = () => spawnSync(process.execPath, [join(here, "run-all.mjs"), "r1", "10", "build", "build", "--unattended"], {
        cwd: here, encoding: "utf8", timeout: 20_000,
        env: { PATH: `${root}:${dirname(process.execPath)}`, DOCKER_CALLS: marker, HOME: root, TMPDIR: root,
          BENCH_APP_CPUS: "1", BENCH_APPS: "corten", BENCH_API_CONTAINER: "fixture-api" },
      });
      if (direct) {
        const held = takeBuildCustody(root);
        try {
          const contender = run();
          assert.equal(contender.status, 1, contender.stdout + contender.stderr);
          assert.match(contender.stdout, /another Fullstack process holds custody/);
          assert.ok(!existsSync(marker), "a second unattended round cannot reset Docker");
          assert.equal(readFileSync(progressFile, "utf8"), original);
        } finally { rmdirSync(held); }
      }
      const child = run();
      const progress = readFileSync(progressFile, "utf8");
      assert.ok(!existsSync(rebuilt), "the previously started app was not built again");
      if (direct) {
        assert.equal(child.status, 1, child.stdout + child.stderr);
        assert.match(child.stdout, /build container custody is unresolved/);
        assert.equal(progress, original, "custody refusal must not repair or append to a torn journal");
        assert.ok(!existsSync(marker), "a known reboot of a journaled build does not settle a direct build");
        assert.equal(readFileSync(pending, "utf8"), "");
        const clearGuard = `${noPendingDirectBuild(join(here, "results"))}\nprintf cleared`;
        const attempt = spawnSync("bash", ["-c", clearGuard], { encoding: "utf8" });
        assert.equal(attempt.status, 4, attempt.stderr);
        assert.equal(attempt.stdout, "");
        rmSync(pending);
        const stillTorn = run();
        assert.equal(stillTorn.status, 1, stillTorn.stdout + stillTorn.stderr);
        assert.match(stillTorn.stdout, /line cut short/);
        assert.equal(readFileSync(progressFile, "utf8"), original);
        const otherRound = join(here, "results", ".other", PENDING_DIRECT_BUILD);
        mkdirSync(dirname(otherRound));
        symlinkSync(join(root, "not-created"), otherRound);
        const dangling = spawnSync("bash", ["-c", clearGuard], { encoding: "utf8" });
        assert.equal(dangling.status, 4, dangling.stderr);
        rmSync(otherRound);
        const redirectedRound = join(here, "results", "redirected");
        symlinkSync(join(root, "not-created"), redirectedRound);
        const redirected = spawnSync("bash", ["-c", clearGuard], { encoding: "utf8" });
        assert.equal(redirected.status, 4, redirected.stderr);
        assert.equal(redirected.stdout, "");
        rmSync(redirectedRound);
      } else if (rebuild) {
        assert.equal(child.status, 1, child.stdout + child.stderr);
        assert.match(child.stdout, /build container custody is unresolved/);
        assert.equal(progress, original, "a different boot does not settle an unresolved builder");
        assert.ok(!existsSync(marker), "no reset or other Docker command was reached");
        const clearGuard = `${noPendingDirectBuild(join(here, "results"))}\nprintf cleared`;
        const attempt = spawnSync("bash", ["-c", clearGuard], { encoding: "utf8" });
        assert.equal(attempt.status, 4, attempt.stderr);
        assert.equal(attempt.stdout, "");
        assert.ok(existsSync(builderNote), "the relaunch guard did not clear the note");
        rmSync(builderNote); // Fixture only: no Docker operation has occurred.
      } else if (first === boot) {
        assert.equal(child.status, 1, child.stdout + child.stderr);
        assert.match(child.stdout, /stopped in its build step.*Docker build containers may still run/);
        assert.ok(!existsSync(marker), "no Docker command was reached");
        assert.match(progress, / failed\n$/);
      } else {
        assert.equal(child.status, 0, child.stdout + child.stderr);
        assert.match(child.stdout, /finished test summary/);
        assert.ok(existsSync(marker), "reset was reached after a known different boot");
        assert.match(progress, / finished [a-f0-9]+\n$/);
        assert.equal(progress.split("\n").filter((line) => line.endsWith(`start build ${boot}`)).length, 1);
        const attempt = spawnSync("bash", ["-c", `${noPendingDirectBuild(join(here, "results"))}\nprintf cleared`], { encoding: "utf8" });
        assert.equal(attempt.status, 0, attempt.stderr);
        assert.equal(attempt.stdout, "cleared");
      }
    }
  } finally { rmSync(root, { recursive: true, force: true }); }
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
  assert.match(standaloneBrowserCommand("/bench", "r1"), /node run-all\.mjs 'r1' 10 browser browser && /);
  assert.deepEqual(stepsUntil("browser", "browser"), { steps: ["browser"], error: null });
  assert.deepEqual(stepsUntil("cold-start", steps.at(-1) ?? "").steps, steps);
  assert.deepEqual(stepsUntil("count", "conform").steps, ["count", "conform"]);
  assert.match(stepsUntil("build", "browser").error ?? "", /until \(browser\) comes before from \(build\)/);
  assert.match(stepsUntil("browser", "nope").error ?? "", /must each be one of/);
});

test("standalone Browser stops at a refused first phase and takes fresh build custody for its second phase", {
  skip: process.platform !== "linux" && "the standalone droplet uses Linux boot custody",
}, () => {
  const checkout = mkdtempSync(join(tmpdir(), "standalone-browser-custody-"));
  const lock = takeBuildCustody(checkout);
  const root = join(checkout, "bench/fullstack");
  const marker = join(root, "results/prior", PENDING_DIRECT_BUILD);
  const trace = join(checkout, "calls");
  try {
    rmdirSync(lock);
    for (const dir of [dirname(marker), join(checkout, "bench/browser")]) {
      mkdirSync(dir, { recursive: true });
    }
    writeFileSync(join(checkout, "cargo"), "#!/bin/bash\nexit 99\n", { mode: 0o700 });
    writeFileSync(join(checkout, "first-phase.mjs"), `
      const { runSteps } = await import(${JSON.stringify(new URL("./round.mjs", import.meta.url).href)});
      try {
        await runSteps(["browser"], [["browser", 1, "browser.mjs"]], {
          call: async (_, [file]) => file === "browser.mjs"
            ? { code: +process.env.FIRST_EXIT || null, stopped: process.env.FIRST_STOP || null }
            : { code: 0, stopped: null },
          progress: () => {}, skip: () => {}, reset: () => {}, build: async () => {},
          open: async () => null, close: () => {}, strictBrowser: true, linux: true,
          clock: () => 0, summary: ["summarize.mjs"], done: () => {},
        });
      } catch (e) {
        console.error(e.message);
        process.exitCode = 1;
      }
    `);
    writeFileSync(join(checkout, "node"), `#!/bin/bash
if [ "$PWD" = "$FIXTURE_ROOT" ]; then
  printf 'first: %s\\n' "$*" >>"$FIXTURE_TRACE"
  if [ -n "$FIRST_EXIT$FIRST_STOP" ]; then exec "$REAL_NODE" "$HOME/first-phase.mjs"; fi
  if [ -n "$TAKE_AFTER_FIRST" ]; then mkdir -- "$FIXTURE_LOCK"; fi
  if [ -n "$MARK_AFTER_FIRST" ]; then printf pending >"$FIXTURE_MARKER"; fi
else
  [ -d "$FIXTURE_LOCK" ] || exit 91
  printf 'second: %s\\n' "$*" >>"$FIXTURE_TRACE"
fi
`, { mode: 0o700 });
    const run = (/** @type {Record<string,string>} */ extras) => {
      writeFileSync(trace, "");
      return spawnSync("/bin/bash", ["-c", standaloneBrowserCommand(checkout, "r7")], {
        cwd: root, env: { HOME: checkout, PATH: `${checkout}:/usr/bin:/bin`, FIXTURE_ROOT: root, FIXTURE_LOCK: lock,
          FIXTURE_MARKER: marker, FIXTURE_TRACE: trace, REAL_NODE: process.execPath, ...extras }, encoding: "utf8", timeout: 5_000,
      });
    };
    const first = "first: run-all.mjs r7 10 browser browser\n";
    const failed = run({ FIRST_EXIT: "23" });
    assert.equal(failed.status, 1, failed.stderr);
    assert.match(failed.stderr, /browser.mjs exited with 23/);
    assert.equal(readFileSync(trace, "utf8"), first);
    const stopped = run({ FIRST_STOP: "fixture browser deadline" });
    assert.equal(stopped.status, 1, stopped.stderr);
    assert.match(stopped.stderr, /fixture browser deadline/);
    assert.equal(readFileSync(trace, "utf8"), first);
    const busy = run({ TAKE_AFTER_FIRST: "1" });
    assert.equal(busy.status, 4, busy.stderr);
    assert.match(busy.stderr, /another Fullstack process holds custody/);
    assert.equal(readFileSync(trace, "utf8"), first);
    assert.ok(existsSync(lock), "do not release the other runner's lock");
    rmdirSync(lock);
    const unresolved = run({ MARK_AFTER_FIRST: "1" });
    assert.equal(unresolved.status, 4, unresolved.stderr);
    assert.match(unresolved.stderr, /build container custody is unresolved/);
    assert.equal(readFileSync(trace, "utf8"), first);
    assert.equal(readFileSync(marker, "utf8"), "pending");
    assert.equal(existsSync(lock), false, "release only custody taken by this phase");
    rmSync(marker);
    const positive = run({});
    assert.equal(positive.status, 0, positive.stderr);
    assert.equal(readFileSync(trace, "utf8"), first + "second: run-all.mjs r7\n");
    assert.equal(existsSync(lock), false);
    mkdirSync(join(checkout, ".cargo"));
    mkdirSync(join(checkout, "rust-bin"));
    renameSync(join(checkout, "cargo"), join(checkout, "rust-bin/cargo"));
    writeFileSync(join(checkout, ".cargo/env"), 'export PATH="$HOME/rust-bin:/usr/bin:/bin:$PATH"\n');
    const fromRustup = run({ PATH: checkout });
    assert.equal(fromRustup.status, 0, fromRustup.stderr);
    assert.equal(readFileSync(trace, "utf8"), first + "second: run-all.mjs r7\n");
  } finally {
    if (existsSync(lock)) rmdirSync(lock);
    rmSync(checkout, { recursive: true, force: true });
  }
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
