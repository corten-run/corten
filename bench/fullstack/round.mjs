// The parts of a round that run-all.mjs and the former launcher share and round.test.mjs tests: the
// steps, run-all.mjs's calls with their time limits, where a stopped round goes on, and the systemd
// unit a round runs under on a droplet. No side effects.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fstatSync, readSync, writeSync } from "node:fs";
import { posix } from "node:path";
import { HALT_EXIT } from "./count-perf.mjs";
import { hostCountError, journalBudget, journalName, readCountProgress, steps } from "./count-progress.mjs";

export { buildRestartError, countRestartError, hostCountError, journalOwnsBuild, readCountProgress, steps, unfinishedBuildStart } from "./count-progress.mjs";

/**
 * How long the build step may run, all apps together (minutes): it starts no app's build past this,
 * and skips the rest, so the round ends within its unit's hours. r14, the first droplet round
 * with builds, took 44.5 minutes for all eighteen apps (Leptos the longest, 14.2), so this is
 * about five times what a round needs (it was 420, set from a loaded desktop, until r14 measured
 * it), and only a hung or far slower build reaches it: two hung builds, stopped at 90 minutes
 * each, and the rest at r14's pace come to about 210. With the other limits and nineteen apps the
 * unit's hours allow at most 257 (round.test.mjs checks). Counted from each start, as
 * the unit's hours are: after a restart in the build step only builds are left, and a fresh
 * budget still fits the fresh hours.
 */
export const buildBudgetMinutes = 240;

/** build.mjs could not confirm container creation or removal. Do not reset or continue. */
export const HALT_BUILD_EXIT = 4;

/**
 * The apps that compile to native code build first, so a budget that runs out drops the
 * interpreted apps, whose builds are short and change little, rather than the stacks Corten is
 * most like.
 */
export const compiledFirst = ["corten", "leptos", "topcoat", "axum-maud", "gin", "drogon"];

/** A round that names a direct child of results on every supported filesystem. */
export const roundDirectory = (/** @type {string} */ round) =>
  /^[A-Za-z0-9]/.test(round) && !/[^A-Za-z0-9_-]/.test(round) &&
  !/^(?:aux|con|nul|prn|com[0-9]|lpt[0-9])$/i.test(round);

/**
 * Why a round's name does not fit its tier, or null. A full round of the defaults tier is r<n>,
 * the rounds trend.mjs reads; a full round of the matched tier is m<n>, so its numbers, measured
 * with the production profile, never enter the defaults tier's trend. A step run on its own (one
 * app measured again, a matrix alone) may use another name, as the defaults tier's experiments do,
 * but never writes the matched tier's numbers into an r<n> round or the defaults' into an m<n>.
 * @param {string} round
 * @param {string} tier "defaults" or "matched"
 * @param {{ full?: boolean }=} options full: run-all.mjs, summarize.mjs and the former launcher, which
 *   make or read a whole round
 */
export const roundNameError = (round, tier, { full = false } = {}) => {
  if (tier === "matched") {
    if (/^m\d+$/.test(round)) return null;
    if (full || /^r\d+$/.test(round)) return `a matched-tier round is named m<n> (m1), not ${round}, so the defaults tier's trend (r<n>) never reads it`;
    return null;
  }
  return /^m\d+$/.test(round) ? `${round} is a matched-tier round's name (m<n>): run it with BENCH_TIER=matched (the former launcher --tier matched), or name it otherwise` : null;
};

/**
 * The steps run-all.mjs runs from `from` through `until`, or why that range has none.
 * @param {string} from
 * @param {string} until
 * @returns {{ steps: string[], error: string | null }}
 */
export const stepsUntil = (from, until) => {
  const start = steps.indexOf(from);
  const end = steps.indexOf(until);
  if (start < 0 || end < 0) return { steps: [], error: `from and until must each be one of ${steps.join(", ")}` };
  if (end < start) return { steps: [], error: `until (${until}) comes before from (${from})` };
  return { steps: steps.slice(start, end + 1), error: null };
};

/**
 * The steps the former launcher's browser suite runs with run-all.mjs: the browser step alone (parity, look,
 * bytes, browser timing), then bench/browser's pass. Not the build step after it: in round browser-4
 * (2026-11-11, a c-8; its log, not committed, as the round stopped there) build.mjs took 11, 22 and
 * 8 minutes for Corten, Leptos and topcoat, the first three it builds, and the builds' budget
 * (buildBudgetMinutes) with the browser step does not fit the suite's three-hour unit.
 */
export const browserSuite = { from: "browser", until: "browser" };

/**
 * Why a former launcher suite cannot start with this fixtures/items.json, or null. The full-stack,
 * browser and hardening rounds serve their items from it (the item API, harden's item server) and
 * git does not keep it, so a fresh checkout has none; the live suite has no items. A file that is
 * empty or not JSON with the items the rounds load (item_1) fails the same way. It refuses two
 * cases that could run: a round going on from the build step, which reads no items, and one going
 * on with --host on a droplet that still has an earlier upload's file.
 * @param {string} suite fullstack, live, browser or harden
 * @param {string | null} text the file's contents, or null when there is none
 */
export const fixtureError = (suite, text) => {
  if (suite === "live") return null;
  const round = `a ${{ fullstack: "full-stack", harden: "hardening" }[suite] ?? suite} round`;
  const how = "Copy one from a checkout that has it, or write it with node bench/fullstack/fixtures/fetch.mjs from a rust-item-detail API on :18400 (not in this repository; bench/fullstack/README.md, Running it, and REVIEW.md)";
  if (text === null) return `bench/fullstack/fixtures/items.json is missing: ${round} serves its items from it, and git does not keep it. ${how}`;
  let items;
  try { items = JSON.parse(text); } catch { items = null; }
  if (!items || typeof items !== "object" || !("item_1" in items)) return `bench/fullstack/fixtures/items.json is empty, not JSON or has no item_1, so ${round}'s item API cannot serve it. ${how}`;
  return null;
};

/** The minutes run-all.mjs may wait for each app to start before the browser step. */
export const startMinutes = 2;

/**
 * The hours a full-stack round's unit may run (the former launcher): every call's limit, the waits for the
 * apps to start and the build budget fit in it (round.test.mjs checks). r14 ran in 6.3 hours, from
 * cold start to its summary. 23 from #813, whose mixed phase gave the api page call 80 minutes more.
 */
export const fullstackHours = 23;

/** The minutes each of run-ssr.mjs's four calls may take for one pass (`calls`). */
const ssrLimits = [140, 150, 220, 150];

/**
 * The hours a full-stack round of `passes` load passes may run: `fullstackHours`, and each pass
 * after the first adds its run-ssr.mjs calls' limits (round.test.mjs checks they fit).
 * @param {number} passes
 */
export const hoursFor = (passes) => fullstackHours + Math.ceil(((passes - 1) * ssrLimits.reduce((a, b) => a + b, 0)) / 60);

/** How long an unattended call may write nothing before it is stopped (the longest quiet stretch in r5-r8 was 26 minutes, in count.mjs). */
export const idleMinutes = 60;

/** After a call's process exits, how long run-all.mjs waits for its output to close before it releases it (superviseCall). */
export const outputReleaseMs = 10_000;

/** After a stopped call is sent SIGTERM, how long before SIGKILL (superviseCall). */
export const killGraceMs = 30_000;

/**
 * Watches one of run-all.mjs's calls, `child` (spawned detached when unattended, so it leads its
 * own process group, whose ID is its PID), and resolves to its exit code and, when it was stopped
 * or its output released, why. Past `limitMs`, or quiet for `idleMs`, it is stopped: SIGTERM to
 * its group, then SIGKILL after `graceMs`, each sent from a timer only while the call's process
 * has not been reaped (an unreaped leader, even a zombie, keeps the group's number its own; once
 * reaped, the number may be another group's, so it is never signalled again).
 *
 * It settles on the process's exit, not on its output closing: something it started (a detached
 * descendant, or a group member that outlived it) can hold the output open after it exits, and
 * `close` then never comes. The output gets `releaseMs` after the exit to close; then it is
 * destroyed and the call settles with its exit code and a reason, so a released output never
 * reads as a clean success. A stopped call whose process does not exit at all is released
 * `graceMs + releaseMs` after the stop, left running unreferenced, and settles the same way.
 * Either release settles with `live` true: whatever held the output (or the process itself) was
 * not seen to end, so its cleanup is unconfirmed, and the caller starts no more work on the host,
 * neither a clean slate nor the next call (runSteps, buildStep). A process that could not be
 * started (it has no PID; Node sets its exit code before the error comes) settles with a reason,
 * never as an exit.
 * The effects are passed in so round.test.mjs runs this with its own.
 * @param {import("node:events").EventEmitter & { pid?: number, exitCode: number | null, signalCode: string | null, stdout?: any, stderr?: any, unref: () => void }} child
 * @param {{
 *   label: string,
 *   limitMs: number,
 *   idleMs: number,
 *   signalGroup: (pid: number, signal: NodeJS.Signals) => void,
 *   write: (chunk: Buffer) => void,
 *   tickMs?: number,
 *   graceMs?: number,
 *   releaseMs?: number,
 * }} options
 * @returns {Promise<{ stopped: string | null, code: number | null, live: boolean }>}
 */
export function superviseCall(child, { label, limitMs, idleMs, signalGroup, write, tickMs = 15_000, graceMs = killGraceMs, releaseMs = outputReleaseMs }) {
  return new Promise((done) => {
    const started = Date.now();
    let heard = started;
    /** @type {string | null} */
    let stopped = null;
    /** @type {number | null} */
    let code = null;
    let settled = false;
    /** @type {ReturnType<typeof setTimeout> | undefined} */
    let grace;
    /** @type {ReturnType<typeof setTimeout> | undefined} */
    let release;
    let live = false;
    const reaped = () => child.exitCode !== null || child.signalCode !== null;
    // Checked and sent in one step, from a timer: never for a process already reaped.
    const signal = (/** @type {NodeJS.Signals} */ s) => {
      if (reaped() || !child.pid) return;
      try { signalGroup(child.pid, s); } catch {}
    };
    const settle = (/** @type {string | null} */ why) => {
      if (settled) return;
      settled = true;
      clearInterval(watch); clearTimeout(grace); clearTimeout(release);
      done({ stopped: stopped && why ? `${stopped}; ${why}` : stopped ?? why, code, live });
    };
    const arm = (/** @type {number} */ ms) => {
      if (release !== undefined) return;
      release = setTimeout(() => {
        const running = !reaped();
        child.stdout?.destroy(); child.stderr?.destroy();
        if (running) child.unref();
        // Released after an exit too: what holds the output may still run, beside any later work.
        live = true;
        settle(running ? `${label} was still running ${Math.round(ms / 1000)} s after it was stopped, so it was left and its output released`
          : `${label} exited ${code ?? child.signalCode} but its output stayed open ${Math.round(ms / 1000)} s after, so it was released`);
      }, ms);
    };
    for (const stream of [child.stdout, child.stderr]) stream?.on("data", (/** @type {Buffer} */ chunk) => { heard = Date.now(); write(chunk); });
    const watch = Number.isFinite(limitMs) || Number.isFinite(idleMs) ? setInterval(() => {
      if (stopped || reaped()) return;
      if (Date.now() - started > limitMs) stopped = `${label} ran longer than ${Math.round(limitMs / 60_000)} minutes, so it was stopped`;
      else if (Date.now() - heard > idleMs) stopped = `${label} printed nothing for ${Math.round(idleMs / 60_000)} minutes, so it was stopped`;
      else return;
      signal("SIGTERM");
      grace = setTimeout(() => signal("SIGKILL"), graceMs);
      arm(graceMs + releaseMs);
    }, tickMs) : undefined;
    child.on("exit", (exit) => {
      code = exit;
      clearInterval(watch); clearTimeout(grace);
      clearTimeout(release); release = undefined;
      arm(releaseMs);
    });
    child.on("close", (exit) => { code ??= exit; settle(null); });
    // A process that could not be started: no PID, and no exit comes, only this and its close. Node
    // has already set its exit code (a negative errno), so the PID alone tells it from an exit.
    child.on("error", (/** @type {Error} */ e) => { if (child.pid === undefined) settle(`${label} could not be started: ${e.message}`); });
  });
}

/** Where an app's build comes in the build step: the compiled apps first, the rest as given. */
const rank = (/** @type {string} */ name) => (compiledFirst.includes(name) ? compiledFirst.indexOf(name) : compiledFirst.length);

/**
 * run-all.mjs's calls, in order, as [step, limit in minutes, script, ...arguments]. Unattended, a
 * call still running at its limit is stopped and the rest of its step skipped. The limits are at
 * least twice the longest each call took in r14, with eighteen apps: cold start 12 minutes, each
 * run-ssr.mjs call 66 to 69 (the JSON calls have 150, since they take the JSON-only apps too:
 * nineteen with aspnet-aot, about 72, estimated by app count), count 33, look.mjs 3.2, browser
 * timing 14.7, the others under a minute, and build.mjs, one call an app, at most 14.2 (Leptos),
 * against its 90. The api page call has 220: from #813 it ends each app with the mixed phase, its
 * 60 s, up to 60 s for the answers still to come after it and the page and one post before it,
 * about 2 minutes an app, so about 105 with eighteen (estimated). conform.mjs, new after r14, took about 2.8 minutes an app locally (two apps in
 * 340 s, Docker Desktop on a busy machine), so nineteen about 55 (estimated): it has 120. A build
 * call that is stopped skips only its app.
 * With twenty apps (FastAPI and Express, added after r16), the same per-app estimates put the
 * fixture page call at about 74 of its 140 minutes (1.9 times, not twice) and the others within
 * their limits.
 * @param {string} round
 * @param {string} browserRuns
 * @param {string[]} names the apps that render the pages (they serve the JSON too)
 * @param {string[]} urls where the browser step reaches each, in the same order (the matched tier's through the edge)
 * @param {string[]} [jsonOnly] the apps that serve only the JSON (`pages: false`)
 * @param {number} [passes] each load phase's passes (run-ssr.mjs): its calls' limits are that many
 *   times one pass's
 * @param {string[]} [pageOnly] page apps left out of the JSON phases (another app serves their JSON)
 * @returns {[string, number, string, ...string[]][]}
 */
export const calls = (round, browserRuns, names, urls, jsonOnly = [], passes = 1, pageOnly = []) => [
  ["cold-start", 30, "cold-start.mjs", round, "10", [...names, ...jsonOnly].join(",")],
  ["fixture", ssrLimits[0] * passes, "run-ssr.mjs", round, "fixture", "300", names.join(","), "page", String(passes)],
  ["fixture", ssrLimits[1] * passes, "run-ssr.mjs", round, "fixture", "300", [...names.filter((n) => !pageOnly.includes(n)), ...jsonOnly].join(","), "json", String(passes)],
  ["api", ssrLimits[2] * passes, "run-ssr.mjs", round, "api", "150", names.join(","), "page", String(passes)],
  ["api", ssrLimits[3] * passes, "run-ssr.mjs", round, "api", "150", [...names.filter((n) => !pageOnly.includes(n)), ...jsonOnly].join(","), "json", String(passes)],
  ["count", 70, "count.mjs", round, "3", [...names, ...jsonOnly].join(",")],
  // The feature matrix from the round's own images, before the browser step starts every app.
  ["conform", 120, "conform.mjs", [...names, ...jsonOnly].join(","), round],
  ["browser", 10, "parity.mjs"],
  ["browser", 15, "look.mjs"],
  ["browser", 10, "bytes.mjs", round],
  ["browser", 30, "browser.mjs", ...names.map((n, i) => `${n}=${urls[i]}`), `runs=${browserRuns}`, `out=${round}/browser.json`],
  ...[...names].sort((a, b) => rank(a) - rank(b)).map((n) => /** @type {[string, number, string, ...string[]]} */ (["build", 90, "build.mjs", round, n])),
];

/**
 * Where a round goes on from, read from its progress file: "<time> boot" each time run-all.mjs
 * starts (before it does anything else), "<time> start <step>", "<time> end <step>", and
 * "<time> finished" or "<time> failed" at the end. Boot and finish can carry a count identity.
 * `boots` counts the starts so far.
 * `skip` is the step that was running when the round stopped (its host restarted: a lockup
 * panics the kernel, which reboots it, or it was power-cycled); it is not run again. `next` is the
 * step to run next, or null when only the summary is left.
 *
 * The build step is one app at a time, each started with "<time> build <app>": a restart in it
 * goes on in the same step, and `built` lists the apps whose builds started (each finished, failed
 * or was running at the restart, and none is built again); `skip` is then "build" and `app` the
 * app that was building, the only one skipped. `app` is null otherwise.
 * @param {string} progress
 * @param {string} from the step the round started at
 */
export function resumeAt(progress, from = steps[0]) {
  /** @type {string | null} */
  let running = null;
  let next = steps.indexOf(from);
  let boots = 0;
  /** @type {"finished" | "failed" | null} */
  let ended = null;
  /** @type {string[]} */
  const built = [];
  for (const line of progress.split("\n")) {
    const [, what, step] = line.trim().split(" ");
    if (what === "build" && step && running === "build") built.push(step);
    else if (what === "start" && steps.includes(step)) running = step;
    else if (what === "end" && steps.includes(step)) { running = null; next = steps.indexOf(step) + 1; }
    else if (what === "boot") boots += 1;
    else if (what === "finished" || what === "failed") ended = what;
  }
  if (running === "build") return { ended, skip: built.length ? "build" : null, app: built.at(-1) ?? null, next: "build", boots, built };
  if (running) next = steps.indexOf(running) + 1;
  return { ended, skip: running, app: null, next: steps[next] ?? null, boots, built };
}

/** Read the boot ID and every progress journal as one sorted observation, or print nothing.
 * @param {string} directory
 */
export const countProgressSnapshot = (directory) => [
  `boot=$(cat /proc/sys/kernel/random/boot_id) || exit 1`,
  `dir=${quote(directory)}`,
  `rows=$(`,
  `  set -o pipefail`,
  `  [[ "$dir" == /* && "$dir" != *$'\\n'* ]] && cd / || exit 1`,
  `  IFS=/ read -r -a parts <<< "\${dir#/}"`,
  `  for part in "\${parts[@]}"; do`,
  `    [[ -n "$part" && "$part" != . && "$part" != .. && -x . && ! -L "./$part" ]] || exit 1`,
  `    if [ ! -e "./$part" ]; then`,
  // A failed stat behind an unreadable directory is not evidence of absence.
  `      present=$(find . -mindepth 1 -maxdepth 1 -printf '%f\\0' | (while IFS= read -r -d '' entry; do if [ "$entry" = "$part" ]; then printf x; fi; done)) || exit 1`,
  `      [ -z "$present" ] || exit 1`,
  `      exit 0`,
  `    fi`,
  `    cd -- "./$part" || exit 1`,
  `  done`,
  `  [ -x . ] || exit 1`,
  `  LC_ALL=C find . -maxdepth 1 -name 'results-*.progress' -printf '%f\\0' | LC_ALL=C sort -z | (`,
  `    size=0`,
  `    while IFS= read -r -d '' file; do`,
  `      [[ "$file" =~ ^${journalName}$ ]] && [ ! -L "$file" ] && [ -f "$file" ] || exit 1`,
  `      data=$(timeout 5s head -c ${journalBudget} -- "$file" | base64 -w0) || exit 1`,
  `      size=$((size + \${#file} + \${#data} + 2))`,
  `      [ "$size" -le ${journalBudget} ] || exit 1`,
  `      printf '%s %s\\n' "$file" "$data"`,
  `    done`,
  `  )`,
  `) || exit 1`,
  `printf '%s\\nprogress-v1\\n' "$boot"`,
  `[ -z "$rows" ] || printf '%s\\n' "$rows"`,
  `printf 'end progress\\n'`,
].join("\n");

export const JOURNALED_BUILD_ARG = "--journaled-build";
export const PENDING_DIRECT_BUILD = ".build-pending";
export const REBUILD_PENDING_PREFIX = ".docker-rebuild-";
export const REBUILD_PENDING_SUFFIX = ".pending.json";
export const rebuildPendingNote = (/** @type {string} */ round) => REBUILD_PENDING_PREFIX + round + REBUILD_PENDING_SUFFIX;
export const FULLSTACK_BOOT_ID = "[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}";
export const STANDALONE_CHECKOUT = "/bench";
export const COLLECTION_OWNER_PREFIX = "collect-";
export const buildCustodyPrefix = (/** @type {string} */ checkout) => `${checkout}.fullstack-custody-`;

/** A launch can replace the checkout, so preserve unresolved build custody in every round.
 * @param {string} results absolute Fullstack results directory on the droplet
 * @param {string} refusal
 */
export const noPendingDirectBuild = (results, refusal = "build container custody is unresolved; nothing is cleared") =>
  `(root=${quote(results)}
  [ ! -L "$root" ] && { [ ! -e "$root" ] || [ -d "$root" ]; } || exit 4
  shopt -s dotglob nullglob
  for entry in "$root"/*; do
    case "$entry" in "$root"/${quote(REBUILD_PENDING_PREFIX)}*${quote(REBUILD_PENDING_SUFFIX)}) exit 4 ;; esac
    [ ! -L "$entry" ] || exit 4
    [ ! -d "$entry" ] || {
      marker="$entry/${PENDING_DIRECT_BUILD}"
      [ ! -e "$marker" ] && [ ! -L "$marker" ]
    } || exit 4
  done) || { echo ${quote(refusal)} >&2; exit 4; }`;

/**
 * What is read of a round's unit to tell whether it has ended, in one `systemctl show` (one
 * GetAll of the unit's properties, which systemd answers in one reply, so its state and its queued
 * job cannot come from different moments): its state, a job queued for it (Job, empty when none;
 * a start waiting its turn leaves the unit inactive until the job runs), which run of it this is
 * (InvocationID) and when its state last changed. Those two tell runs apart only while systemd
 * keeps the unit loaded: once a unit that is not enabled stops, systemd unloads it, and it then
 * reads `InvocationID=` and `StateChangeTimestampMonotonic=0`, as a unit that never ran (systemd
 * 255). So two snapshots that agree show the unit ended at both moments, not that no run came and
 * went between them. Two separate queries can tear: a start that completes between a state read
 * and a job-queue read reads as inactive with nothing queued while the unit is active.
 */
export const unitProperties = ["ActiveState", "SubState", "Job", "InvocationID", "StateChangeTimestampMonotonic"];

/**
 * A shell function, `snap`, that prints one snapshot of the unit (unitProperties as
 * "Name=value" words, sorted by name, on one line) and fails when the query failed or its answer
 * is not each of those properties exactly once.
 * @param {string} unitName the round's unit, without ".service"
 */
export const unitSnapshot = (unitName) => {
  const keys = `${[...unitProperties].sort().join(" ")} `;
  return `snap() { snapout=$(systemctl show ${unitProperties.map((p) => `-p ${p}`).join(" ")} ${quote(`${unitName}.service`)}) || return 1; snapout=$(printf '%s\\n' "$snapout" | LC_ALL=C sort); [ "$(printf '%s\\n' "$snapout" | sed 's/=.*//' | tr '\\n' ' ')" = ${quote(keys)} ] || return 1; printf '%s\\n' "$snapout" | tr '\\n' ' ' | sed 's/ $//'; }`;
};

/**
 * A snapshot unitSnapshot printed, as its properties, or null when it is not one.
 * @param {string} line
 * @returns {Record<string, string> | null}
 */
export const parseSnapshot = (line) => {
  const words = line.trim().split(" ");
  const names = [...unitProperties].sort();
  if (words.length !== names.length) return null;
  /** @type {Record<string, string>} */
  const fields = {};
  for (const [i, word] of words.entries()) {
    const at = word.indexOf("=");
    if (word.slice(0, at) !== names[i]) return null;
    fields[names[i]] = word.slice(at + 1);
  }
  return fields;
};

/**
 * Whether a unit has ended, from two snapshots taken before and after whatever else was read
 * (the round's log, its results, its control group): both readable, the same, inactive or failed,
 * and no job queued, so the unit was ended when each was taken. That does not show that no run
 * came and went between them (a stopped unit that is not enabled is unloaded and reads as one that
 * never ran; unitProperties). What is relied on is the unit ended at the moment it matters:
 * the former launcher destroys a droplet whose round started only on snapshots taken after its download,
 * and the clear re-reads the progress file and the unit (clearAfterCustody). Nothing is collected,
 * cleared or destroyed on less: a single snapshot, or a state and a queue read apart, may be a
 * moment a start was completing.
 * @param {string} before
 * @param {string} after
 */
export const snapshotsEnded = (before, after) => {
  const first = parseSnapshot(before);
  return first !== null && parseSnapshot(after) !== null && before.trim() === after.trim()
    && (first.ActiveState === "inactive" || first.ActiveState === "failed") && first.Job === "";
};

/**
 * The script the former launcher runs on a droplet before it starts a round there, before it removes
 * anything an earlier round of that name left (its progress file, or all of /bench). It disables
 * and stops the round's unit, so a reboot cannot start the old round again while the new one is
 * set up, and refuses (exit 4, as a launch refused for its custody exits; a reason on stderr,
 * nothing on stdout) unless each of these is confirmed by a query that itself succeeded:
 * - the unit is known to systemd and both its disable and its stop succeeded, or systemd confirms
 *   it has no such unit (LoadState not-found), when there is nothing to disable or stop;
 * - it cannot start at boot: `systemctl is-enabled` says disabled, static or masked (a known unit),
 *   and no wants or requires link to it is left in `unitDir` (which a unit file without an
 *   [Install] section would not remove);
 * - it is inactive (or failed) with no job queued for it, from one snapshot (unitSnapshot): a
 *   start queued for a disabled unit (a manual `systemctl start` waiting its turn) leaves it
 *   inactive with no control group until the job runs, so its state alone does not show it;
 * - no process is left anywhere in its control group, its descendants included: the group's
 *   cgroup v2 `cgroup.events` reads `populated 0`, or the group's directory is absent from a
 *   readable cgroup v2 hierarchy (`cgroup.procs` lists only the group's own processes, not those
 *   of a child group a process moved itself into);
 * - a second snapshot, taken after the control group, the boot's ID and the progress file are
 *   read, is the same as the first (snapshotsEnded), so the unit was ended when each was taken: a
 *   start that completed after the first reads as changed. A run that started and ended between
 *   them may not (unitProperties); the clear's second check re-reads the progress file and refuses
 *   if any journal changed (clearAfterCustody).
 * A unit that cannot be confirmed so may be running, so this refuses rather than fails: the
 * launch then leaves the droplet as it is. The host's progress journals must also be readable.
 * It prints the snapshot only after the second check, for relaunchError to inspect.
 * With `observe` (clearAfterCustody's second check) it disables and stops nothing: it only reads,
 * so a unit that started again since the first check reads as active, or enabled, or with a job
 * queued, or changed between its snapshots, and refuses.
 * @param {string} unitName the round's unit, without ".service"
 * @param {string} progressFile the full-stack round's progress file on the droplet
 * @param {{ unitDir?: string, cgroupRoot?: string, observe?: boolean }} [paths] systemd's unit directory and
 *   the cgroup v2 mount (tests point these elsewhere), and whether only to read
 */
export const relaunchCustody = (unitName, progressFile, { unitDir = "/etc/systemd/system", cgroupRoot = "/sys/fs/cgroup", observe = false } = {}) => {
  const name = `${unitName}.service`;
  const service = quote(name);
  const cgRoot = quote(cgroupRoot);
  // What a state that should not be is read after: the stop, or (only reading) the first check.
  const since = observe ? "since the launch's custody check" : "after its stop";
  return [
    `refuse() { echo "unit ${unitName}: $*" >&2; exit 4; }`,
    unitSnapshot(unitName),
    // One property of a snapshot.
    `field() { printf '%s\\n' "$1" | tr ' ' '\\n' | sed -n "s/^$2=//p"; }`,
    // A different installed unit may predate the checkout gate. Refuse before provisioning
    // or stopping anything, and check again immediately before clearing.
    ...peerUnitFence(service, unitDir),
    `load=$(systemctl show -p LoadState --value ${service}) || refuse "its load state could not be read"`,
    `case "$load" in`,
    // Nothing to disable or stop; whether something of it still runs is checked below all the same.
    `  not-found) ;;`,
    `  "") refuse "its load state could not be read" ;;`,
    ...(observe ? ["  *)"] : [
      `  *) systemctl disable --quiet ${service} >&2 || refuse "its disable failed"`,
      `     systemctl stop ${service} >&2 || refuse "its stop failed"`,
    ]),
    // is-enabled exits 1 for a disabled unit, so its answer is read, not its exit status.
    `     enabled=$(systemctl is-enabled ${service} 2>/dev/null)`,
    `     case "$enabled" in disabled|static|masked) ;; *) refuse "it is \${enabled:-of unknown enablement} ${observe ? "since the launch's custody check" : "after its disable"}, so a boot could start it" ;; esac ;;`,
    `esac`,
    `for link in ${quote(unitDir)}/*.wants/${service} ${quote(unitDir)}/*.requires/${service}; do`,
    `  if [ -e "$link" ] || [ -L "$link" ]; then refuse "$link is left, so a boot could start it"; fi`,
    `done`,
    // The unit's state and its queued job from one query, before everything else read here.
    `before=$(snap) || refuse "its state and job could not be read"`,
    `job=$(field "$before" Job)`,
    `[ -z "$job" ] || refuse "a job for it is queued ${since} (job $job), so it may yet start"`,
    `state=$(field "$before" ActiveState)`,
    `case "$state" in inactive|failed) ;; *) refuse "it is \${state:-of unknown state} ${since}" ;; esac`,
    `cg=$(systemctl show -p ControlGroup --value ${service}) || refuse "its control group could not be read"`,
    // With no group of its own known, the one systemd would give it is checked.
    `[ -n "$cg" ] || cg=/system.slice/${service}`,
    `case "$cg" in /*) ;; *) refuse "its control group $cg is not a path" ;; esac`,
    `[ -r ${cgRoot}/cgroup.controllers ] || refuse "no cgroup v2 hierarchy can be read at ${cgroupRoot}, so whether something of it still runs is not known"`,
    `dir=${cgRoot}"$cg"`,
    `if [ -e "$dir" ] || [ -L "$dir" ]; then`,
    // A cgroup file's size reads 0, so its content is read.
    `  events=$(cat "$dir/cgroup.events") || refuse "its control group's events could not be read"`,
    `  populated=$(printf '%s\\n' "$events" | sed -n 's/^populated \\([01]\\)$/\\1/p')`,
    `  [ "$populated" = 0 ] || refuse "it still has processes ${since} (or its control group's events say nothing of them)"`,
    `fi`,
    `report=$(bash -c ${quote(countProgressSnapshot(posix.dirname(progressFile)))}) || refuse "the progress file inventory could not be read"`,
    // The same snapshot after everything else read here: the unit was ended at both, and a start
    // that completed after the first reads as changed (one that came and went between them may
    // not; the clear re-reads the progress file).
    `after=$(snap) || refuse "its state and job could not be read again"`,
    `[ "$after" = "$before" ] || refuse "it changed while its custody was read (from $before to $after), so it may have started"`,
    `printf '%s\\n' "$report"`,
  ].join("\n");
};

/**
 * Where the former launcher holds the host's shared checkout during launch or collection:
 * a symbolic link whose target is the owner's token, made with `ln -sT`,
 * which fails when anything is at the path (without -T, a directory there would get the link
 * inside it), so launches of different rounds cannot both hold it. Outside /bench, which a launch
 * removes, and kept across a reboot.
 */
const checkoutGate = "/var/lib/corten-bench";
/** @param {string} [gate] */
export const launchLock = (gate = checkoutGate) => `${gate}/launch.lock`;
export const launchGuardPath = `${checkoutGate}/start-round.sh`;
export const countProgressPath = `${checkoutGate}/count-progress.mjs`;

/**
 * Whether a path in the former launcher's upload is a file only a droplet's round writes and run-all.mjs
 * or the former launcher reads there (a round's progress file or log): one from this working tree, put on
 * the droplet by the upload, would stand in for the droplet's own (a local "t finished" line made
 * a new round read as finished). The upload leaves them out and refuses an archive holding one.
 * @param {string} member a path as `tar -t` lists it
 */
export const hostOnlyFile = (member) => /^(?:\.\/)?bench\/(?:fullstack|live)\/results-[^/]+\.(?:progress|log)$/.test(member.trim());

// Tar's exclusion wildcards can cross a slash and can also match a parent directory.
const roundOutputRoots = ["bench/fullstack/results-", "bench/live/results-"];
const roundOutputEnds = [".progress", ".log"];
export const roundOutputTarArgs = roundOutputRoots.flatMap(root => roundOutputEnds.map(end => `--exclude=./${root}*${end}`));
const excludedRoundOutput = (/** @type {string} */ path) => roundOutputRoots.some(root => {
  if (!path.startsWith(root)) return false;
  const tail = path.slice(root.length);
  return roundOutputEnds.some(end => tail.endsWith(end) || tail.includes(`${end}/`));
});

/** @param {string} cwd @param {NodeJS.ProcessEnv} [env] */
export function uploadedSourceDirty(cwd, env = process.env) {
  const pathspecMode = /^GIT_(?:LITERAL|GLOB|NOGLOB|ICASE)_PATHSPECS$/i;
  const gitEnv = Object.fromEntries(Object.entries(env).filter(([key]) => !pathspecMode.test(key)));
  // An operator's tar options can override wildcard matching. Keep the old,
  // conservative status check when we cannot rely on the upload exclusions.
  const customTar = Object.entries(env).some(([key, value]) => key.toUpperCase() === "TAR_OPTIONS" && value);
  const result = spawnSync("git", ["status", "--porcelain", "-z", "--untracked-files=all", "--", ".", ":!bench/fullstack/results"],
    { cwd, env: gitEnv, encoding: "utf8" });
  if (result.status !== 0) return true;
  // A tracked record makes the tree dirty before any second path of a rename is read.
  return result.stdout.split("\0").some(row => row !== "" && (customTar || !row.startsWith("?? ") || !excludedRoundOutput(row.slice(3))));
}

/** Refuse unresolved per-round reservations from controllers predating the host-wide lock. */
const legacyLaunchFence = (/** @type {string} */ lock) => {
  const gate = quote(posix.dirname(lock));
  return [
    `[ -d ${gate} ] && [ ! -L ${gate} ] || { echo "standalone launch reservations could not be read" >&2; exit 4; }`,
    `legacy=$(find ${gate} -mindepth 1 -maxdepth 1 -name 'launch-*.lock' -print -quit) || { echo "standalone launch reservations could not be read" >&2; exit 4; }`,
    `[ -z "$legacy" ] || { echo "a legacy launch reservation remains; verify the old controller and unit are stopped before clearing it" >&2; exit 4; }`,
  ].join("\n");
};

/**
 * Takes the launch lock for `token`, or exits 3 with how to clear it when another launch holds it
 * or something else is at its path (a directory or file, which `rm` alone may not remove). One this
 * token already holds (a step tried again after its connection dropped) is taken again. Whichever
 * way, it goes on only when the lock then reads as `token`'s own link.
 * @param {string} lock launchLock's path
 * @param {string} token this launch's own, which no other launch has
 */
export const takeLaunch = (lock, token) => [
  `mkdir -p ${quote(lock.slice(0, lock.lastIndexOf("/")) || "/")} || exit 1`,
  legacyLaunchFence(lock),
  `ln -sT ${quote(token)} ${quote(lock)} 2>/dev/null`,
  `if [ "$(readlink ${quote(lock)} 2>/dev/null)" != ${quote(token)} ]; then`,
  `  echo "the launch lock ${lock} is held ($(readlink ${quote(lock)} 2>/dev/null || echo 'not a link: something else is at its path')): another launcher is active on this host, or one stopped part way through its launch. When none is and no benchmark unit is running or queued, remove it on the droplet (rm ${lock}) and launch again" >&2`,
  "  exit 3",
  "fi",
].join("\n");

const resumeLogMarker = "--- corten-bench standalone resume ---";
const resumeLogBoundary = `\n${resumeLogMarker}\n`;

/** Fence the old log before enabling a resumed unit, which may first start at boot. */
export const fenceResumeLog = (/** @type {string} */ lock, /** @type {string} */ token, /** @type {string} */ log) => [
  "{",
  ownsLaunch(lock, token),
  `(printf %s ${quote(resumeLogBoundary)} >> ${quote(log)} && sync -d -- ${quote(log)}) || { echo "could not save the resume log boundary; the unit is not enabled" >&2; exit 4; }`,
  ownsLaunch(lock, token),
  "}",
].join("\n");

export const logPreviewRows = 32;
/** Runs on the standalone host. It must not close over anything in this module. */
async function reportRoundLog(/** @type {string} */ marker, /** @type {number} */ limit) {
  const { createHash } = await import("node:crypto");
  const { StringDecoder } = await import("node:string_decoder");
  const hash = createHash("sha256");
  const decoder = new StringDecoder("utf8");
  const preview = /** @type {string[]} */ ([]);
  let done = false, failed = false, rows = 0, first = true;
  const width = 512, overlap = "round failed".length - 1;
  let prefix = "", suffix = "", oversized = false, lineDone = false, lineFailed = false;
  const piece = (/** @type {string} */ raw) => {
    const text = raw.replaceAll("\r", "");
    const room = width - prefix.length;
    oversized ||= text.length > room;
    prefix += text.slice(0, room);
    const scan = suffix + text;
    lineDone ||= scan.includes("all done");
    lineFailed ||= scan.includes("round failed");
    suffix = scan.slice(-overlap);
  };
  const line = (/** @type {boolean} */ terminated) => {
    const boundary = !first && terminated && !oversized && prefix === marker;
    first = false;
    if (boundary) {
      done = failed = false;
      rows = 0;
    } else {
      done ||= lineDone;
      failed ||= lineFailed;
      if (lineDone || lineFailed || /^\d{4}-|step failed|step \S+ skipped|browser suite|^\|/.test(prefix)) {
        preview[rows++ % limit] = prefix;
      }
    }
    prefix = suffix = "";
    oversized = lineDone = lineFailed = false;
  };
  const scanChunk = (/** @type {string} */ text) => {
    let start = 0, end;
    while ((end = text.indexOf("\n", start)) !== -1) {
      piece(text.slice(start, end));
      line(true);
      start = end + 1;
    }
    piece(text.slice(start));
  };
  for await (const bytes of process.stdin) {
    hash.update(bytes);
    scanChunk(decoder.write(bytes));
  }
  scanChunk(decoder.end());
  line(false);
  for (let i = Math.max(0, rows - limit); i < rows; i++) console.log(preview[i % limit]);
  console.log(`log complete ${+done} ${+failed} ${rows} ${hash.digest("hex")}`);
}

/** Read on the host, returning only a bounded display preview and the tail segment's verdict. */
export const summarizeRoundLog = (/** @type {string} */ log) => {
  // A lost read may already have yielded an old finish. Do not print the summary unless
  // both the reader and the filter succeed. The intact log is transferred in the archive.
  const source = `await (${reportRoundLog.toString()})(${JSON.stringify(resumeLogMarker)}, ${logPreviewRows})`;
  const command = `cat ${quote(log)} 2>/dev/null | node --input-type=module -e ${quote(source)} 2>/dev/null`;
  return `if report=$(bash -o pipefail -c ${quote(command)}); then printf '%s\\n' "$report"; else echo 'log unreadable'; fi`;
};

/**
 * Starts the round's unit once the launch still holds its lock (ownsLaunch, exit 4 and nothing
 * started otherwise), and fails (exit 1) unless `systemctl start` succeeded and the unit is then
 * active. It prints "start settled 0" only when `systemctl start` returned 0. For a generated
 * unit that means the guard took the checkout gate and reported readiness. A start that returned
 * anything else may only have lost its reply from systemd
 * (over D-Bus) while its job goes on, and no later query of the manager can tie what it reads to
 * this start, so it prints nothing. The former launcher runs it under the flock its other steps use; output
 * without that line (startSettled) leaves whether the unit is starting unknown.
 * @param {string} lock
 * @param {string} token
 * @param {string} unitName
 */
export const startUnit = (lock, token, unitName) => [
  ownsLaunch(lock, token),
  `systemctl start ${quote(unitName)}; started=$?`,
  `[ "$started" = 0 ] && echo "start settled 0"`,
  `[ "$started" = 0 ] && systemctl is-active --quiet ${quote(unitName)} || exit 1`,
].join("\n");

/**
 * Whether startUnit's output says its `systemctl start` succeeded, so that start can no longer run.
 * @param {string} output
 */
export const startSettled = (output) => /^start settled 0$/m.test(output.replaceAll("\r", ""));

/**
 * Fails (exit 4) unless the launch lock is still `token`'s, so no step of a launch whose lock was
 * cleared goes on beside another launch.
 * @param {string} lock
 * @param {string} token
 */
export const ownsLaunch = (lock, token) => [
  `[ "$(readlink ${quote(lock)} 2>/dev/null)" = ${quote(token)} ] || { echo "this launch no longer holds ${lock}: another launch may have started since, so this one stops" >&2; exit 4; }`,
  legacyLaunchFence(lock),
].join("\n");

/** Replace an owned reservation without opening the host to a new launch. Run under the remote flock. */
export const handoffToCollection = (/** @type {string} */ lock, /** @type {string} */ token, /** @type {string} */ next) => {
  const staging = quote(`${lock}.${next}`);
  return [
    ": corten-bench launch to collection handoff",
    ownsLaunch(lock, token),
    `ln -sT -- ${quote(next)} ${staging} || exit 4`,
    `mv -fT -- ${staging} ${quote(lock)} || { rm -f -- ${staging}; exit 4; }`,
    ownsLaunch(lock, next),
  ].join("\n");
};

// A peer installed or loaded for this checkout might not use the current host gate.
const peerUnitFence = (/** @type {string} */ service, /** @type {string} */ unitDir) => [
  `peers=$(find ${quote(unitDir)} -mindepth 1 -maxdepth 1 -name 'corten-bench-*.service' ! -name ${service} -printf x -quit) || refuse "other installed benchmark units could not be checked"`,
  `[ -z "$peers" ] || refuse "a different benchmark unit is installed for the shared checkout; use a fresh droplet or independently retire the other unit"`,
  // A filtered list-unit-files can exit 1 for a normal empty match. Read the complete
  // service-file inventory so a failed query cannot be mistaken for an absent peer.
  `installed=$(systemctl list-unit-files --type=service --no-legend --no-pager) || refuse "other installed benchmark units could not be checked"`,
  `while read -r other rest; do`,
  `  case "$other" in ${service}) ;; corten-bench-*.service) refuse "a different benchmark unit is installed for the shared checkout; use a fresh droplet or independently retire the other unit" ;; esac`,
  `done <<< "$installed"`,
  `loaded=$(systemctl list-units --all --plain --no-legend --no-pager 'corten-bench-*.service') || refuse "other loaded benchmark units could not be checked"`,
  `while read -r other rest; do`,
  `  case "$other" in ''|${service}) ;; *) refuse "a different benchmark unit is loaded for the shared checkout; use a fresh droplet or independently retire the other unit" ;; esac`,
  `done <<< "$loaded"`,
];

/** @param {string} lock @param {string} token @param {string} unitName */
export const collectionFence = (lock, token, unitName) => [
  ownsLaunch(lock, token),
  'refuse() { echo "standalone collection refused: $*" >&2; exit 4; }',
  // Once the new token is installed, a generated unit cannot pass its start guard.
  // A unit that already passed it would still hold the checkout gate.
  `flock -nx ${quote(posix.dirname(lock))} true || refuse "a unit may still hold the checkout gate"`,
  // Direct builds take the boot-scoped lock before checking the collection owner.
  // Once we hold that owner, only an already admitted build can still do work.
  `IFS= read -r build_boot </proc/sys/kernel/random/boot_id && [[ "$build_boot" =~ ^${FULLSTACK_BOOT_ID}$ ]] || refuse "could not confirm the build custody boot ID"`,
  `build_lock=${quote(buildCustodyPrefix(STANDALONE_CHECKOUT))}"$build_boot"`,
  `[ ! -e "$build_lock" ] && [ ! -L "$build_lock" ] || refuse "a Fullstack build may still hold checkout custody"`,
  noPendingDirectBuild(`${STANDALONE_CHECKOUT}/bench/fullstack/results`,
    "standalone collection refused: build container custody is unresolved; nothing is downloaded or deleted"),
  ...peerUnitFence(quote(`${unitName}.service`), "/etc/systemd/system"),
].join("\n");

/**
 * The reservation is effective across a reboot only for a unit whose installed start
 * goes through the guard. A legacy or modified unit can yield diagnostic archives,
 * but not normal publication or deletion.
 * @param {string} token held launch or collection reservation
 * @param {string} unitName
 * @param {Parameters<typeof unit>[0]} expected
 */
export const installedStartFence = (token, unitName, expected) => {
  const service = quote(`${unitName}.service`);
  const fragment = quote(`/etc/systemd/system/${unitName}.service`);
  const guard = quote(launchGuardPath);
  const body = createHash("sha256").update(unit({ ...expected, hours: 1 / 3600 })).digest("hex");
  const guardedBody = createHash("sha256").update(launchGuard({ token: "CORTEN_BOOT_OWNER" })).digest("hex");
  return [
    'unproved() { exit 79; }',
    `reload=$(systemctl show -p NeedDaemonReload --value ${service}) && [ "$reload" = no ] || unproved`,
    `load=$(systemctl show -p LoadState --value ${service}) || unproved`,
    `path=$(systemctl show -p FragmentPath --value ${service}) || unproved`,
    `dropins=$(systemctl show -p DropInPaths --value ${service}) && [ -z "$dropins" ] || unproved`,
    `case "$load" in`,
    `  not-found) [ -z "$path" ] && [ ! -e ${fragment} ] && [ ! -L ${fragment} ] || unproved ;;`,
    `  loaded)`,
    `    [ "$path" = ${fragment} ] && [ -f ${fragment} ] && [ ! -L ${fragment} ] || unproved`,
    // The saved budget can differ (for example, because of the number of passes).
    `    installed=$(set -o pipefail; sed -E 's/^RuntimeMaxSec=[1-9][0-9]*$/RuntimeMaxSec=1/' ${fragment} | sha256sum) && [ "${"${installed%% *}"}" = ${body} ] || unproved`,
    `    [ -f ${guard} ] && [ ! -L ${guard} ] || unproved`,
    `    owner=$(sed -nE 's/^  expected_owner=([A-Za-z0-9._-]+)$/\\1/p' ${guard}) || unproved`,
    `    case "$owner" in ''|*[!a-zA-Z0-9._-]*) unproved ;; esac`,
    `    [ "$owner" != ${quote(token)} ] || unproved`,
    `    start=$(set -o pipefail; sed -E 's/^  expected_owner=[A-Za-z0-9._-]+$/  expected_owner=CORTEN_BOOT_OWNER/' ${guard} | sha256sum) && [ "${"${start%% *}"}" = ${guardedBody} ] || unproved ;;`,
    `  *) unproved ;;`,
    `esac`,
  ].join("\n");
};

/**
 * Releases the launch lock if `token` holds it (and the clear marker it left), then fails unless
 * the lock is no longer `token`'s. Another launch's lock is left as it is.
 * @param {string} lock
 * @param {string} token
 */
export const releaseLaunch = (lock, token) => [
  ": corten-bench launch release",
  `if [ "$(readlink ${quote(lock)} 2>/dev/null)" = ${quote(token)} ]; then rm -f ${quote(`${lock}.cleared`)} ${quote(lock)}; fi`,
  `[ "$(readlink ${quote(lock)} 2>/dev/null)" != ${quote(token)} ]`,
].join("\n");

/**
 * Clears what an earlier round left (`clear`) in the same step as a check that the launch still
 * holds its lock and a second custody check (`custody`, relaunchCustody with `observe`, which
 * stops nothing) whose output must equal the first's (`expected`): a unit that started again (that
 * check fails on it), a progress file that changed, another boot since then, or a second check
 * that failed for any other reason refuses (exit 4, as a lock no longer held does) and clears
 * nothing; a clear that fails exits 1. A step tried again after it cleared (its connection
 * dropped) finds its own marker beside the lock and does not clear again; releaseLaunch removes
 * the marker. Optional `prepare` may set up private staging before the second observation, but
 * must not change the checkout or anything the observation reads.
 * @param {{ lock: string, token: string, custody: string, expected: string, prepare?: string, clear: string }} step
 */
export const clearAfterCustody = ({ lock, token, custody, expected, prepare, clear }) => {
  const marker = quote(`${lock}.cleared`);
  // A command substitution drops trailing line breaks, from both sides alike.
  // Send a digest rather than the inventory back in an SSH argument.
  const want = createHash("sha256").update(expected.replaceAll("\r\n", "\n").replace(/\n+$/, "")).digest("hex");
  return [
    ownsLaunch(lock, token),
    `if [ "$(cat ${marker} 2>/dev/null)" = ${quote(token)} ]; then exit 0; fi`,
    // Lock the state directory, not a file under /bench which the clear could unlink.
    `exec 9<${quote(posix.dirname(lock))} || exit 4`,
    `flock -nx 9 || { echo "the shared benchmark checkout is in use or its lock could not be acquired, so nothing is cleared" >&2; exit 4; }`,
    ...(prepare ? [`{ ${prepare}; } || exit 1`] : []),
    `now=$(bash -c ${quote(custody)}) || { echo "the round's unit could not be confirmed stopped and disabled, as the launch's custody check read it, at its clear (above), so nothing is cleared" >&2; exit 4; }`,
    `actual=$(printf '%s' "$now" | sha256sum) || { echo "could not hash the custody observation, so nothing is cleared" >&2; exit 4; }`,
    `[ "\${actual%% *}" = ${quote(want)} ] || { echo "the round's unit or progress journal inventory changed between the launch's custody check and its clear, so nothing is cleared" >&2; exit 4; }`,
    ownsLaunch(lock, token),
    `(${clear}) || exit 1`,
    `printf '%s' ${quote(token)} > ${marker} || exit 1`,
  ].join("\n");
};

/**
 * Why a round may not start again on a droplet it ran on, read from relaunchCustody's output, or
 * null. Refuse an unfinished count or build from any round in this boot, or an unreadable observation.
 * @param {string} output
 */
export function relaunchError(output) {
  return hostCountError(readCountProgress(output));
}

/**
 * Appends `line` and its newline to the progress file open on `fd` (read and append, "a+"), every
 * byte of it, or throws: `write` (writeSync) may write fewer bytes than it was given, and is called
 * again for the rest, and one that writes none, or throws, leaves the line cut short and this
 * throws, so a step whose start was not written whole is not started. A last line a write before
 * this one cut short is ended first, so this line, "failed" included, is read on its own; until
 * then countRestartError reads that cut line as a count step that did not end. The caller syncs.
 * @param {number} fd
 * @param {string} line
 * @param {(fd: number, buffer: Buffer, offset: number, length: number) => number} [write]
 */
export function appendLine(fd, line, write = writeSync) {
  const { size } = fstatSync(fd);
  const last = Buffer.alloc(1);
  const cut = size > 0 && readSync(fd, last, 0, 1, size - 1) === 1 && last[0] !== 0x0a;
  const bytes = Buffer.from(`${cut ? "\n" : ""}${line}\n`, "utf8");
  for (let at = 0; at < bytes.length;) {
    const n = write(fd, bytes, at, bytes.length - at);
    if (!Number.isSafeInteger(n) || n <= 0) throw new Error(`the progress line ${JSON.stringify(line)} was cut short: ${at} of its ${bytes.length} bytes were written`);
    at += n;
  }
}

/**
 * The apps whose build calls are in `all` and not in `built`, in the order they run: what the
 * build step has left.
 * @param {ReturnType<typeof calls>} all
 * @param {string[]} built
 */
export const buildsLeft = (all, built) => all.filter(([step]) => step === "build").map((c) => String(c.at(-1))).filter((app) => !built.includes(app));

/**
 * run-all.mjs's build step: each build call in `all` in turn, one app's, skipping the apps in
 * `built` (their builds started before a restart) and starting none once the step has run past
 * `buildBudgetMinutes`, when it skips the rest, naming them. A call stopped at its limit, or one
 * whose build.mjs exited with an error (build.mjs records an app's failed step itself and exits 0,
 * so an error exit means it could not), skips that app alone and asks for `reset` (a clean slate:
 * the containers and images it left); the next app's build goes on. A call with unconfirmed
 * container custody, stopped by the supervisor, killed by a signal, or left running or with
 * output released (superviseCall's `live`) stops the round instead: a local exit cannot prove
 * the daemon-side containers ended. No clean slate and no next build. `built` gets each app as its
 * build starts, after `progress` has recorded it, so a restart during it skips that app. The
 * effects are run-all.mjs's, passed in, so round.test.mjs runs this loop itself.
 * @param {ReturnType<typeof calls>} all
 * @param {string[]} built
 * @param {{
 *   minutes: () => number,
 *   call: (limit: number, args: string[]) => Promise<{ stopped: string | null, code: number | null, live?: boolean }>,
 *   progress: (what: string) => void,
 *   skip: (step: string, why: string) => void,
 *   reset: () => void,
 * }} effects `minutes` since the step started
 */
export async function buildStep(all, built, { minutes, call, progress, skip, reset }) {
  for (const [step, limit, ...args] of all) {
    if (step !== "build") continue;
    const app = String(args.at(-1));
    if (built.includes(app)) continue;
    if (minutes() > buildBudgetMinutes) {
      skip("build", `the builds ran past ${buildBudgetMinutes} minutes, so these were not built: ${buildsLeft(all, built).join(", ")}`);
      return;
    }
    progress(`build ${app}`);
    built.push(app);
    const result = await call(limit, args);
    leftRunning("build", result, skip);
    const { stopped, code } = result;
    if (code === HALT_BUILD_EXIT || stopped || code === null) {
      const why = code === HALT_BUILD_EXIT ? `build.mjs stopped on unresolved custody for ${app}`
        : `${stopped ?? "build.mjs was killed by a signal"} before container cleanup was confirmed for ${app}`;
      skip("build", `${why}, so the round stops here and nothing more runs on this host`);
      throw new Error(why);
    }
    if (code !== 0) {
      skip("build", `build.mjs exited with ${code} for ${app}, so its results may be missing; the next app's build goes on`);
      reset();
    }
  }
}

/**
 * Stops the round where a call was left running or its output released (superviseCall's `live`):
 * it, or something it started that held its output, was not seen to end, so it may still hold the
 * host's cores, containers or counters, and no clean slate, later call or step may run beside it.
 * Records why as `step`'s skip and throws.
 * @param {string} step
 * @param {{ stopped: string | null, live?: boolean }} result
 * @param {(step: string, why: string) => void} skip
 */
function leftRunning(step, { stopped, live }, skip) {
  if (!live) return;
  const why = stopped ?? "a call was left running";
  skip(step, `${why}, so the round stops here and nothing more runs on this host`);
  throw new Error(`${why}; the round stopped in its ${step} step`);
}

/**
 * Why a count call's end stops the round, or null. count.mjs exits HALT_EXIT when a perf it started
 * was not seen to end; a count call stopped by run-all.mjs (past its limit or quiet too long) or
 * killed by a signal ended before count.mjs could see its perfs end, and the probe's runs in a
 * process group of its own, which that stop does not reach. Either may leave a perf counting or
 * stuck in the kernel, so nothing more runs on the host. Any other exit, an error included, is
 * count.mjs's after it saw every perf it started end.
 * @param {{ stopped: string | null, code: number | null }} result
 */
export function countHalt({ stopped, code }) {
  if (code === HALT_EXIT) return `count.mjs exited ${HALT_EXIT}: a perf it started was not seen to end`;
  if (stopped) return `${stopped}, before count.mjs saw every perf it started end`;
  if (code === null) return "count.mjs was killed by a signal before it saw every perf it started end";
  return null;
}

/**
 * run-all.mjs's steps in `list` and then the summary. A call stopped at its limit skips the rest of
 * its step and asks for `reset`; `build` runs the build step (buildStep), `open` and `close` start
 * and stop what a step needs (the browser step's apps; `open` gives why browser.mjs cannot run, or
 * null), and `done` is called once the summary has run, before the round is recorded finished. A
 * count call whose end stops the round (countHalt), or any call left running after its stop or
 * whose output was released (superviseCall's `live`), stops it there: the reason is recorded as the step's skip, and no later
 * call, clean slate, step or summary runs, nor is the step's end or the round's finish recorded; this throws, and run-all.mjs records the round failed, which it does not
 * start again (resumeAt). The effects are run-all.mjs's, passed in, so round.test.mjs runs this
 * loop itself.
 * @param {string[]} list
 * @param {ReturnType<typeof calls>} all
 * @param {{
 *   call: (limit: number, args: string[]) => Promise<{ stopped: string | null, code: number | null, live?: boolean }>,
 *   progress: (what: string) => void,
 *   skip: (step: string, why: string) => void,
 *   reset: () => void,
 *   build: (started: number) => Promise<void>,
 *   open: (step: string) => Promise<string | null>,
 *   close: (step: string) => void,
 *   strictBrowser?: boolean,
 *   linux: boolean,
 *   clock: () => number,
 *   summary: string[],
 *   done: () => void,
 * }} effects
 */
export async function runSteps(list, all, { call, progress, skip, reset, build, open, close, strictBrowser = false, linux, clock, summary, done }) {
  for (const step of list) {
    if (step === "count" && !linux) continue;
    progress(`start ${step}`);
    // The matched tier's browser timing reaches the apps through the edge: without it, only
    // browser.mjs is skipped (parity, look and bytes reach the apps directly).
    const edgeFailed = await open(step);
    if (edgeFailed) skip(step, `browser.mjs: ${edgeFailed}`);
    if (step === "browser" && strictBrowser && edgeFailed) {
      close(step);
      throw new Error(`browser.mjs could not start: ${edgeFailed}`);
    }
    if (step === "build") await build(clock());
    else for (const [, limit, ...args] of all.filter(([s, , script]) => s === step && !(edgeFailed && script === "browser.mjs"))) {
      const result = await call(limit, args);
      // A count's own halt is named first (it says why a perf may still count); any call left
      // running or with its output released stops the round all the same.
      const halt = step === "count" ? countHalt(result) : null;
      if (halt) {
        skip(step, `${halt}, so the round stops here and nothing more runs on this host`);
        throw new Error(`${halt}; the round stopped in its count step`);
      }
      leftRunning(step, result, skip);
      if (step === "count" && result.code !== 0) throw new Error(`count.mjs exited with ${result.code}; the round stopped in its count step`);
      if (step === "browser" && strictBrowser && (result.stopped || result.code !== 0)) {
        close(step);
        throw new Error(result.stopped ?? `${args[0]} exited with ${result.code}; the standalone browser phase failed`);
      }
      if (result.stopped) {
        skip(step, result.stopped);
        reset();
        break;
      }
    }
    close(step);
    progress(`end ${step}`);
  }
  progress("start summary");
  // A round whose summary failed has not finished.
  const result = await call(10, summary);
  leftRunning("summary", result, skip);
  if (result.stopped || result.code !== 0) throw new Error(result.stopped ?? `summarize.mjs exited with ${result.code}`);
  done();
  progress("finished");
}

/**
 * Whether a round that has started `boots` times may start again: at most once a step and twice
 * more. A restart skips the step that was running, or in the build step the one app, so a round
 * could go on restarting through the builds; one that has restarted this often is broken, and
 * stops.
 */
export const mayStart = (/** @type {number} */ boots) => boots + 1 <= steps.length + 2;

/** A single-quoted shell word. */
export const quote = (/** @type {string} */ text) => `'${text.replaceAll("'", "'\\''")}'`;

/**
 * Runs under the checkout flock, before opening the workload script. Both this guard and its
 * count reader are installed from the controller's source, not taken from the uploaded checkout
 * (which a resume can leave at an older revision).
 * @param {{ token: string, progressDir?: string, gate?: string, notify?: string }} options
 */
export function launchGuard({ token, progressDir = "/bench/bench/fullstack", gate = checkoutGate, notify = "/usr/bin/systemd-notify" }) {
  if (!/^[A-Za-z0-9._-]+$/.test(token)) throw new Error("invalid standalone launch owner");
  const lock = quote(launchLock(gate));
  const check = [
    `import { hostCountError, readCountProgress } from ${JSON.stringify(`${gate}/count-progress.mjs`)};`,
    'import { readFileSync } from "node:fs";',
    'const why = hostCountError(readCountProgress(readFileSync(0, "utf8")));',
    'if (why) { console.error("standalone start refused: " + why); process.exitCode = 4; }',
  ].join("\n");
  return [
    "set -eu -o pipefail",
    legacyLaunchFence(launchLock(gate)),
    `if [ -L ${lock} ]; then`,
    `  owner=$(readlink -- ${lock}) || exit 4`,
    `  expected_owner=${token}`,
    '  [ "$owner" = "$expected_owner" ] || { echo "standalone start refused: another launch owns the checkout" >&2; exit 4; }',
    `elif [ -e ${lock} ]; then echo "standalone start refused: launch lock is not a link" >&2; exit 4; fi`,
    `if ! snapshot=$(bash -c ${quote(countProgressSnapshot(progressDir))}); then echo "standalone start refused: cannot read the count journals" >&2; exit 4; fi`,
    `printf '%s\\n' "$snapshot" | node --input-type=module -e ${quote(check)}`,
    // The launch is not acknowledged until both the gate and the journal check succeeded.
    `${quote(notify)} --ready`,
    "unset NOTIFY_SOCKET",
    'exec /bin/bash "$1"',
    "",
  ].join("\n");
}

/**
 * The systemd unit a round runs under on a droplet, so it needs no connection to the machine that
 * started it: it runs `script` with bash and appends everything it prints to `log`. With
 * `atBoot` it starts again when the droplet restarts (run-all.mjs --unattended then goes on).
 * systemd stops it, and everything it started, after `hours` (each start counts afresh).
 * @param {{ description: string, script: string, log: string, atBoot: boolean, hours: number, checkoutGate?: string }} options
 */
export function unit({ description, script, log, atBoot, hours, checkoutGate: gate = checkoutGate }) {
  if (!(hours > 0)) throw new Error("a unit needs a time limit");
  // systemd reads % and $ in these lines itself, and a line break would end one.
  if ([description, script, log, gate].some((v) => /[%$\n]/.test(v))) throw new Error("a unit value may not contain %, $ or a line break");
  if (!/^\/[a-zA-Z0-9_./-]+$/.test(gate)) throw new Error("a unit checkout gate must be an absolute unquoted directory");
  return [
    "[Unit]",
    `Description=${description}`,
    "Wants=docker.service",
    "After=docker.service",
    "",
    "[Service]",
    "Type=notify",
    "NotifyAccess=all",
    "TimeoutStartSec=60s",
    "Environment=HOME=/root",
    // Take the gate before the guard checks the journals, and keep it through exec.
    `ExecStart=/usr/bin/flock -nxF -E 4 ${gate} /bin/bash ${gate}/start-round.sh ${script}`,
    `RuntimeMaxSec=${Math.round(hours * 3600)}`,
    `StandardOutput=append:${log}`,
    "StandardError=inherit",
    ...(atBoot ? ["", "[Install]", "WantedBy=multi-user.target"] : []),
    "",
  ].join("\n");
}
