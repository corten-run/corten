// Runs the whole comparison on a fresh DigitalOcean droplet with dedicated CPUs, then destroys it.
// A dedicated host keeps other work off the cores, pins each piece to its own cores, and exposes
// hardware counters for `count.mjs`. Needs `doctl` (authenticated), `ssh`, `scp` and `tar`.
// Usage (from the repository root or anywhere):
//   node bench/fullstack/droplet.mjs <round> --ssh-key <DO key id> [--size c-8 (c-16 for --tier matched)] [--region sfo2]
//   node bench/fullstack/droplet.mjs <round> --host <ip> [--keep]   (reuse a droplet; a round
//     whose count or build step started in this boot and did not end is refused there, as run-all.mjs
//     refuses it, before anything it left is cleared: start it on a new droplet, or reboot this one.
//     A launch holds /var/lib/corten-bench/launch.lock there until the round's unit starts;
//     another launch on this host refuses while it is held. A launch whose unit's start was not
//     acknowledged leaves it, with how to check the round and remove it)
//   --detach: start the round and leave: it runs on the droplet by itself; collect it later.
//   --collect: look at the round once: download its results and destroy the droplet if it has
//     ended (exit 0 when published, 1 when stopped short or unverified), or show where it is (exit 3). It
//     has ended only when its unit reads inactive or failed with no job queued for it, in two
//     snapshots that agree (round.mjs, snapshotsEnded), one taken before its log is read and one
//     after; its droplet is destroyed only once a snapshot after the download still reads so.
//   --attach: wait for a round already started and download it (then destroy its droplet).
//   --from <step>: resume a stamped full-stack checkout on the droplet and keep its earlier results.
//   --stall <minutes>: how long the watch waits for an unresponsive droplet (default 15).
//   --suite live: run bench/live (run.mjs, then summarize.mjs) instead; results in bench/live/results.
//   --apps <a,b,..>: a full-stack round of only these apps (BENCH_APPS on the droplet), to measure a
//     few against each other without the hours all of them take (r14's eighteen: 6.3 from cold
//     start to the summary); only their images are built.
//   --passes <n>: each load phase n times (BENCH_PASSES on the droplet), the apps taking turns, so
//     the tables give each number's median and range and say which differences are within noise
//     (passes.mjs); about n times the load phases' hours, so mostly with --apps. One unless set.
//   --tier matched: a full-stack round of the matched tier (BENCH_TIER on the droplet): its apps,
//     each with the production profile (README, "The matched tier"), reached through the edge
//     (edge.mjs) on cores 4-9 of its own, so on a c-16 or larger (a round on fewer than 16 vCPUs
//     stops before it starts). Its own round name, as the tier runs on its own cadence; the
//     defaults tier unless set.
//   --edge off: a matched round without the edge (BENCH_EDGE=off on the droplet), to compare the
//     same apps reached directly; its summary says so (edge: "off").
//   --suite harden: the hardening step alone (harden.mjs: slow clients, oversized requests and
//     connection floods) for every app of the tier, or those --apps names; results in
//     bench/fullstack/results/.suites/harden/<round>/hardening.json. It runs on its own cadence, not every round,
//     and needs no edge, so a matched one runs on the defaults tier's droplet size.
//   --suite browser: only the browser step of this comparison (run-all.mjs browser through browser:
//     parity, look, bytes, browser timing), then bench/browser's run-all.mjs; results in both
//     bench/fullstack/results/.suites/browser/<round> and bench/browser/results/<round>.
// Fullstack keeps the download in diagnostics/ and publishes a verified result in results/<round>/
// only when that directory is absent. Its raw output is then packed into raw.tar.xz (pack.mjs).
// A droplet this creates is destroyed once its
// round has ended (finished or stopped short, after the download) or when it fails before the round
// starts with host custody and an ended unit confirmed, unless --keep; a droplet passed with
// --host never is.
// The round does not need this machine once it has started: it runs on the droplet under a systemd
// unit, corten-bench-<round>. A full-stack round runs run-all.mjs --unattended, which gives every
// call a time limit, and the droplet's kernel reboots it when it locks up (r8's did, #466): the
// unit starts again at boot and the round goes on from the step after the one it was in, which is
// marked skipped (in the build step, it goes on with the app after the one that was building).
// A watcher that has lost contact cannot confirm exclusive custody and never power-cycles it.
import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { createReadStream, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmdirSync, rmSync } from "node:fs";
import { hostname } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { allApps, buildArgs } from "./apps.mjs";
import { standaloneBrowserCommand, withBuildCustody } from "./build-custody.mjs";
import { checkCountCollection, countFinish, COUNT_OUTPUT, COUNT_RECEIPT, syncDirectory, syncFile } from "./count-admission.mjs";
import { ARCHIVE, pack } from "./pack.mjs";
import { live } from "../live/apps.mjs";
import { passesOf } from "./passes.mjs";
import { clearAfterCustody, collectionFence, COLLECTION_OWNER_PREFIX, countProgressPath, fenceResumeLog, fixtureError, handoffToCollection, hostOnlyFile, hoursFor, installedStartFence, launchGuard, launchGuardPath, launchLock, logPreviewRows, noPendingDirectBuild, ownsLaunch, quote, relaunchCustody, relaunchError, releaseLaunch, roundNameError, roundOutputTarArgs, parseSnapshot, snapshotsEnded, startSettled, startUnit, steps, summarizeRoundLog, takeLaunch, unit, unitSnapshot, uploadedSourceDirty } from "./round.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
const args = process.argv.slice(2);
const round = args[0];
const flag = (/** @type {string} */ name, /** @type {string=} */ fallback) => { const i = args.indexOf(`--${name}`); return i >= 0 ? args[i + 1] : fallback; };
if (!round || round.startsWith("--")) throw new Error("usage: node droplet.mjs <round> (--ssh-key <id> | --host <ip> | --collect | --attach)");
// The round goes into droplet and unit names, paths and shell commands unquoted.
if (!/^[A-Za-z0-9][A-Za-z0-9_-]*$/.test(round)) throw new Error("the round is letters, digits, - and _ (r10)");
const suite = flag("suite", "fullstack") ?? "fullstack";
if (args.includes("--from") && suite !== "fullstack") throw new Error("--from is only for a full-stack round");
// An m<n> round is the matched tier's, so --collect and --attach need no --tier for it.
const tier = flag("tier") ?? (/^m\d+$/.test(round) ? "matched" : "defaults");
if (tier !== "defaults" && tier !== "matched") throw new Error("--tier is defaults or matched");
const edgeOff = flag("edge") === "off";
if (flag("edge") !== undefined && !edgeOff) throw new Error("--edge is off or not given");
if (edgeOff && (tier !== "matched" || suite !== "fullstack")) throw new Error("--edge off is for a matched full-stack round, whose apps are otherwise reached through the edge");
// The matched tier's edge takes six cores the defaults tier gives k6, so its full-stack droplet is
// larger; the hardening step reaches each app directly.
const edged = tier === "matched" && suite === "fullstack";
const size = edged ? "c-16" : "c-8";
if (tier !== "defaults" && suite !== "fullstack" && suite !== "harden") throw new Error(flag("tier") ? "--tier is for a full-stack or hardening round" : `${round} is a matched-tier round's name (m<n>), and that tier is a full-stack or hardening round's: name this one otherwise`);
// A hardening round of the matched tier is not an r<n> round, nor the defaults' an m<n> one.
if (suite === "harden" && roundNameError(round, tier)) throw new Error(/** @type {string} */ (roundNameError(round, tier)));
if (suite === "fullstack" && roundNameError(round, tier, { full: true })) throw new Error(/** @type {string} */ (roundNameError(round, tier, { full: true })));
// The tier's apps, whatever BENCH_TIER says here: the droplet's run reads it from the round's env.
const apps = tier === "matched" ? Object.fromEntries(Object.entries(allApps).filter(([, app]) => /** @type {{ matched?: boolean }} */ (app).matched)) : allApps;
const only = flag("apps")?.split(",").map((n) => n.trim()).filter(Boolean);
for (const app of only ?? []) if (!(app in apps)) throw new Error(`--apps names ${app}, which is not an app${tier === "matched" ? " of the matched tier" : ""}`);
if (only && !only.includes("corten")) throw new Error("--apps must include corten, the reference");
if (only && suite !== "fullstack" && suite !== "harden") throw new Error("--apps is for a full-stack or hardening round");
if (args.includes("--passes") && !/^\d+$/.test(flag("passes") ?? "")) throw new Error("--passes takes a count: 1, 3 or 5");
// A round going on from a step takes the passes its earlier results were run with (launch).
let passes = passesOf(flag("passes"));
if (passes > 1 && suite !== "fullstack") throw new Error("--passes is for a full-stack round");
// The names go into the round's script unquoted.
if (only?.some((app) => !/^[a-z0-9-]+$/.test(app))) throw new Error("an app name is lowercase letters, digits and -");
if (!["fullstack", "live", "browser", "harden"].includes(suite)) throw new Error("--suite is fullstack, live, browser or harden");
const suiteDir = `/bench/bench/${suite === "live" ? "live" : "fullstack"}`;
const name = `corten-bench-${suite === "fullstack" ? "" : `${suite}-`}${round}`;
const unitName = `corten-bench-${round}`;
const collect = args.includes("--collect");
const attach = args.includes("--attach");
const detach = args.includes("--detach");
const keep = args.includes("--keep") || Boolean(flag("host"));
// The last line of a finished run: bench/browser's run-all.mjs prints its own after fullstack's.
const doneMarker = suite === "browser" ? /browser suite (done|finished)/ : /all done/;
const minute = 60_000;
const stallFlag = Number(flag("stall", "15"));
if (!Number.isFinite(stallFlag) || stallFlag <= 0) throw new Error("--stall is a number of minutes");
const stall = stallFlag * minute;
// stdin is never inherited: started from a hidden console, Windows' ssh sometimes keeps waiting on
// that console after the remote command has finished (the r7, r8 and r9 runs each hung for hours
// in one such call; in a test 2 of 6 calls hung with stdin inherited and none of 30 with it
// ignored). Every call also has a time limit, so a hang becomes an error or a retry.
/** @param {string} cmd @param {string[]} cmdArgs @param {{ quiet?: boolean, allowFail?: boolean, timeout?: number, stdio?: import("node:child_process").StdioOptions }} [options] */
const run = (cmd, cmdArgs, { quiet, allowFail, timeout = 2 * minute, ...options } = {}) => {
  const out = quiet ? "pipe" : "inherit";
  const r = spawnSync(cmd, cmdArgs, { encoding: "utf8", stdio: ["ignore", out, out], timeout, ...options });
  const failure = /** @type {any} */ (r.error)?.code === "ETIMEDOUT" ? `no answer within ${timeout / 1000} s`
    : r.error ? r.error.message
    : r.status !== 0 ? (r.stderr || `exit ${r.status}`) : null;
  // The error keeps the exit status (null when the call did not finish), for a caller that reads it.
  if (failure && !allowFail) throw Object.assign(new Error(`${cmd} ${cmdArgs.join(" ")} failed: ${failure}`), { status: r.error ? null : r.status });
  return failure ? { ...r, status: r.status || 1 } : r;
};
const sleep = (/** @type {number} */ ms) => new Promise((r) => setTimeout(r, ms));
// Windows' antivirus can hold a file it just saw written for a moment: a temporary file that cannot
// be removed is left behind rather than failing the round.
const remove = (/** @type {string} */ file) => { try { rmSync(file, { force: true, maxRetries: 10, retryDelay: 500 }); } catch (e) { console.log(`could not remove ${file}: ${/** @type {any} */ (e).code}`); } };
// Only for work that can run again safely: up to `times` attempts, a minute apart; an error
// `final` accepts is not tried again.
const retry = async (/** @type {number} */ times, /** @type {() => unknown} */ work, /** @type {(e: any) => boolean} */ final = () => false) => {
  for (let attempt = 1; ; attempt += 1) {
    try { return work(); } catch (e) {
      if (attempt >= times || final(e)) throw e;
      console.log(`retrying (${attempt} of ${times - 1}): ${String(/** @type {any} */ (e).message).split("\n")[0]}`);
      await sleep(minute);
    }
  }
};

let host = flag("host");
/** @type {string | null} */
let dropletId = null;
/** @type {string | null} */
let runTag = null;
let createUnconfirmed = false;
// Whether this run may destroy the droplet when it stops: before the round starts, and once it has
// ended. A round that is running is never destroyed from here (it goes on by itself).
let mayDestroy = false;
// Launch and collection reserve the same host, with distinct tokens.
const lock = launchLock();
let lockHeld = false;
/** @type {string | null} */
let collectionToken = null;
let deleteDispatched = false;
// Whether the launch sent the round's unit its start and did not hear how it went (launch): the
// round may be running, so the droplet is left as it is, neither collected from nor destroyed.
let startUnknown = false;
// Clearing old progress can leave only the old log until a durable boundary is saved.
// A resumed unit can also start at boot before we send the explicit start.
/** @type {"clearing" | "enabling" | null} */
let resumeSetup = null;
// Whether systemctl's start succeeded but whether the unit was then active could not be read
// (launch): the start can no longer run, so the round is watched as a started one is, but it is
// neither collected from nor destroyed until the watch has seen it end.
let startUnconfirmed = false;
// Whether a step of the launch refused because another launch holds the host's lock, took it, or
// changed what the custody check read, or the custody check could not confirm the round's unit
// stopped (takeLaunch, ownsLaunch, clearAfterCustody, relaunchCustody), or such a step's answer
// never came back (custodyUnconfirmed): something else may be acting on the droplet, so this run
// neither collects from it nor destroys it.
let custodyRefused = false;
/** @type {string | null} */
let progressRefusal = null;
// Why a step of the launch that checks its custody (the custody check, the clear, the builds and
// the unit's files) failed on its last try without saying whether it refused, or null: no answer
// from the droplet within its time limit, ssh's own failure (exit 255) such as a dropped
// connection, or no turn at the droplet's flock within its wait (noTurn), which another launch's
// step may hold. It may have refused there (exit 3 or 4), or not yet have checked, so it is taken
// as a refusal.
/** @type {string | null} */
let custodyUnconfirmed = null;
// Exit statuses of a launch's steps on the droplet (round.mjs): the lock another launch holds
// (takeLaunch), and the lock lost, the round's unit not confirmed stopped, or the custody changed
// since its check (ownsLaunch, relaunchCustody, clearAfterCustody). Neither is tried again after
// the clear: each would refuse again. The custody check is, as its stop may yet take.
const lockHeldElsewhere = (/** @type {any} */ e) => e?.status === 3;
const lockLost = (/** @type {any} */ e) => e?.status === 4;
// A remote call that ended without the droplet's answer (run's status: null for no answer or no
// process, 255 for ssh's own failure).
const noAnswer = (/** @type {any} */ e) => e?.status === null || e?.status === 255;
// The exit status of a remote step that got no turn at the droplet's flock within its wait (flock
// -E): not one the steps' scripts, timeout or ssh exit with, so it is not read as a step's failure.
const flockBusy = 75;
const noTurn = (/** @type {any} */ e) => e?.status === flockBusy;
// A step that checks the launch's custody, tried as `work` does; one whose last try had no answer
// or no turn at the flock marks the launch's custody unconfirmed.
const custodyStep = async (/** @type {() => Promise<unknown>} */ work) => {
  try { return await work(); } catch (e) {
    if (noAnswer(e)) custodyUnconfirmed = "got no answer from the droplet";
    else if (noTurn(e)) custodyUnconfirmed = "got no turn at the droplet's flock within its wait (another launch's step may hold it)";
    throw e;
  }
};
// The corten-bench droplets as [id, name, ip]. Throws when DigitalOcean cannot list them, so no
// decision about which droplet is ours is made from an empty list.
const tagged = () => run("doctl", ["compute", "droplet", "list", "--tag-name", "corten-bench", "--format", "ID,Name,PublicIPv4", "--no-header"], { quiet: true, timeout: minute })
  .stdout.split("\n").map((l) => l.trim().split(/\s+/)).filter(([id]) => id);
const destroy = () => {
  if (dropletId && !keep && mayDestroy) {
    // Three tries a minute apart (synchronous: this also runs on SIGINT).
    let deleted = false;
    for (let i = 0; i < 3 && !deleted; i += 1) {
      if (i) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, minute);
      if (!stillEnded(watchedEnd, i ? "the failed deletion" : "the final pre-delete check", true)) {
        mayDestroy = false;
        process.exitCode = 3;
        return;
      }
      if (!i) console.log(`destroying droplet ${dropletId}`);
      deleteDispatched = true;
      deleted = run("doctl", ["compute", "droplet", "delete", dropletId, "--force"], { allowFail: true, timeout: minute }).status === 0;
    }
    if (!deleted) {
      console.log(`could not delete droplet ${dropletId}: the reservation is retained; reconcile exact host custody and deletion before retrying`);
      if (!process.exitCode) process.exitCode = 3;
    }
    else dropletId = null;
  }
  // The run's own tag, once its droplet is gone (best effort: an empty tag costs nothing).
  if (runTag && !dropletId && !keep && !createUnconfirmed) {
    run("doctl", ["compute", "tag", "delete", runTag, "--force"], { quiet: true, allowFail: true, timeout: minute });
    runTag = null;
  }
};
const leftRunning = () => {
  if (!host) return;
  if (resumeSetup) {
    const reason = resumeSetup === "enabling"
      ? `the boot enable of ${unitName} was not acknowledged; it could start on reboot`
      : "resume preparation did not confirm a new log boundary";
    console.log(`${reason} on the droplet at ${host}, so the droplet and launch lock ${lock} are left in place. Check the unit's enablement, status and queued jobs before any recovery. Do not collect or remove the lock while configuration or startup may still be in flight. If a new boundary for this resume cannot be confirmed, preserve the old log as diagnostic evidence only; it is not a finish for this attempt.`);
    return;
  }
  console.log(`droplet ${host} is left as it is (a round there goes on by itself): collect it with node bench/fullstack/droplet.mjs ${round} --collect${suite === "fullstack" ? "" : ` --suite ${suite}`}${flag("host") ? ` --host ${host}` : ""}`);
};
process.on("SIGINT", () => {
  if (!mayDestroy) leftRunning();
  // A step of this launch may still be running there, so the lock stays.
  if (lockHeld && keep && !resumeSetup) console.log(`the launch lock ${lock} on the droplet at ${host} is left: once no droplet.mjs is launching there and no standalone benchmark unit is running or queued, remove it with ssh root@${host} rm ${lock}`);
  destroy();
  process.exit(130);
});

// Cores: 0 the system and Docker, 1 the app under test, 2-3 the item API (fullstack only), in
// the matched tier 4-9 the edge (edge.mjs), the rest the load; with items in memory the item API is idle, so the load also gets 2-3. Builds,
// which run after the rest, get 1-4: the four vCPUs of a standard CI runner; Corten's and axum +
// Maud's clean build runs again on two vCPUs (1-2) and on all of them, nothing else running then.
// On a c-16 (the matched tier) all of them is sixteen, not a c-8's eight, so that build's time is
// not comparable with a defaults round's; the four- and two-vCPU builds are.
// A droplet's vCPUs are hyperthreads, so all of them may add sibling threads rather than cores.
// The tree goes up without .git, so the commit it is (and whether it differs from it) is said here,
// for conform.mjs's record of what the round's images were built from.
const treeCommit = spawnSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).stdout?.trim() || "unknown";
const treeDirty = uploadedSourceDirty(repo);
const imagesFrom = treeCommit + (treeDirty ? "-dirty" : "");
const envFor = (/** @type {number} */ passes, retainedTree = false) => suite === "live"
  ? "BENCH_APP_CPUS=1 BENCH_LOAD_CPUS=2-$(($(nproc)-1)) BENCH_LIVE_WORKERS=$(($(nproc)-2))"
  : `BENCH_APP_CPUS=1 BENCH_BUILD_CPUS=1-4 BENCH_BUILD_SCALE=1-2,0-$(($(nproc)-1)) BENCH_API_CONTAINER=item-api ${edged ? "BENCH_EDGE_CPUS=4-9 BENCH_LOAD_CPUS=10-$(($(nproc)-1)) BENCH_FIXTURE_LOAD_CPUS=2-3,10-$(($(nproc)-1))" : "BENCH_LOAD_CPUS=4-$(($(nproc)-1)) BENCH_FIXTURE_LOAD_CPUS=2-$(($(nproc)-1))"} CONFORM_IMAGES_FROM=${retainedTree ? "unknown" : imagesFrom}${only ? ` BENCH_APPS=${only.join(",")}` : ""}${passes > 1 ? ` BENCH_PASSES=${passes}` : ""}${tier === "matched" ? " BENCH_TIER=matched" : ""}${edgeOff ? " BENCH_EDGE=off" : ""}`;
// BatchMode: never wait at a prompt. A connection that goes silent is dropped after two minutes.
const sshOptions = ["-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=accept-new", "-o", "ConnectTimeout=20", "-o", "ServerAliveInterval=30", "-o", "ServerAliveCountMax=4"];
const ssh = (/** @type {string} */ script, /** @type {{ quiet?: boolean, allowFail?: boolean, timeout?: number }=} */ options) => run("ssh", [...sshOptions, `root@${host}`, script], options);
const scp = (/** @type {string} */ from, /** @type {string} */ to) => run("scp", ["-q", ...sshOptions, from, to], { timeout: 15 * minute });
// Runs `script` on the droplet for at most `limit` minutes there, one such script at a time: a
// retry after a dropped connection waits for the attempt it replaces (or its time limit) rather
// than running beside it (two apt or docker builds at once). A step that gets no turn within its
// wait exits flockBusy, having run nothing.
const remote = (/** @type {string} */ script, /** @type {number} */ limit, /** @type {{ quiet?: boolean, allowFail?: boolean }=} */ options) => ssh(
  `flock -E ${flockBusy} -w ${limit * 60} /tmp/droplet.lock timeout -k 30 ${limit * 60} bash -c ${quote(script)}`,
  { timeout: (2 * limit + 2) * minute, ...options },
);
const answers = async (/** @type {number} */ tries) => {
  for (let i = 0; i < tries; i += 1) {
    if (ssh("true", { quiet: true, allowFail: true, timeout: 30_000 }).status === 0) return true;
    await sleep(5000);
  }
  return false;
};
// Text files written on the droplet without quoting them through two shells.
const write = (/** @type {string} */ path, /** @type {string} */ text) => `echo ${Buffer.from(text).toString("base64")} | base64 -d > ${path}`;

const log = `${suiteDir}/results-${round}.log`;
const roundScript = `/bench/round-${round}.sh`;
const unitOptions = () => ({
  description: `corten benchmark round ${round} (${suite})`, script: roundScript, log, atBoot: suite === "fullstack",
  hours: suite === "fullstack" ? hoursFor(passes) : suite === "harden" ? 5 : 3,
});
const progressName = `results-${round}.progress`;
const watchProgress = `${suiteDir}/${progressName}`;
// Keep the last line's bytes (including its newline) and read status distinct. A failed tail
// is not proof of absence, and a torn last line must not pass countFinish.
const progressRead = [
  `if [ ! -d ${suiteDir} ] || [ ! -x ${suiteDir} ]; then echo 'progress unreadable'`,
  `elif [ -f ${watchProgress} ]; then`,
  `  if last=$(set -o pipefail; tail -n 1 -- ${watchProgress} | base64 -w0) 2>/dev/null; then`,
  `    printf 'progress present %s\\n' "$last"`,
  `  else echo 'progress unreadable'; fi`,
  // The file tests cannot distinguish absence from a failed stat. Require a successful directory
  // lookup with no match, which also refuses an unreadable target or a dangling link.
  `elif entry=$(find -H ${suiteDir} -maxdepth 1 -name ${progressName} -printf x -quit 2>/dev/null) && [ -z "$entry" ]; then`,
  `  echo 'progress absent'`,
  `else echo 'progress unreadable'; fi\n`,
].join("\n");
const progressRecord = (/** @type {string=} */ line) => line && /^progress (?:absent|present [A-Za-z0-9+/]*={0,2})$/.test(line) ? line : null;
const progressLine = (/** @type {string | null} */ record) => {
  const prefix = "progress present ";
  if (!record?.startsWith(prefix)) return "";
  const line = Buffer.from(record.slice(prefix.length), "base64").toString("utf8");
  return line.endsWith("\n") ? line.slice(0, -1) : "";
};
// host.txt: the CPU model and the rest, since droplets of one size are not all the same machine.
const hostInfo = "(lscpu; lscpu -e; free -m; uname -r; docker --version; node --version; npx playwright --version)";
// No legal round name begins with a dot. A suite download never extracts over a Fullstack
// replay directory, even if one appears after the download has started.
const fullstackResults = ["browser", "harden"].includes(suite) ? join(here, "results", ".suites", suite) : join(here, "results");
/** @typedef {{ snapshot: string, progress: string | null, logDigest?: string }} End */
/** @type {End | null} */
let watchedEnd = null;
let lostEnd = false;
const downloadArchive = async (/** @type {string} */ remoteDir, /** @type {string} */ localName) => {
  const local = localName === "fullstack" ? fullstackResults : join(here, "..", localName, "results");
  const result = join(local, round);
  mkdirSync(local, { recursive: true });
  if (!collectionToken) throw new Error("cannot download without a standalone collection reservation");
  const fence = collectionFence(lock, collectionToken, unitName);
  const prepareResult = suite === "browser"
    ? `{ [ -d results/${round} ] && [ ! -L results/${round} ] || { echo 'Browser producer round directory is absent or is not a directory' >&2; exit 4; }; }`
    : `mkdir -p results/${round}`;
  const copyLog = `cp ${log} results/${round}/run.log`;
  // Fullstack retirement needs the log itself, not an older or partial copy in the results.
  const saveLog = suite === "fullstack"
    ? `cp -T --remove-destination -- ${log} results/${round}/run.log`
    : `(${copyLog} 2>/dev/null || true)`;
  await retry(3, () => remote(`${fence}\ncd ${remoteDir} && ${prepareResult} && ${saveLog} && (${hostInfo} || true) > results/${round}/host.txt 2>&1 && tar -czf /tmp/results.tgz -C results ${round}`, 5), lockLost);
  const diagnostics = join(here, "diagnostics");
  mkdirSync(diagnostics, { recursive: true });
  const stage = mkdtempSync(join(diagnostics, `${round}-`));
  const archive = join(stage, "results.tgz");
  const extracted = join(stage, round);
  await retry(3, () => scp(`root@${host}:/tmp/results.tgz`, archive));
  syncFile(archive);
  syncDirectory(stage);
  syncDirectory(diagnostics);
  syncDirectory(here);
  return { archive, stage, extracted, local, localName, result };
};
/** @typedef {Awaited<ReturnType<typeof downloadArchive>>} Download */
const unpackDownload = (/** @type {Download} */ { archive, stage, extracted, localName }) => {
  run("tar", ["-xzf", archive, "-C", stage], { timeout: 5 * minute });
  if (!lstatSync(extracted, { throwIfNoEntry: false })?.isDirectory()) {
    throw new Error("standalone archive does not contain the round directory");
  }
  if (suite === "fullstack" && !lstatSync(join(extracted, "run.log"), { throwIfNoEntry: false })?.isFile()) {
    throw new Error("Fullstack archive does not contain a regular run.log");
  }
  if (suite === "browser") {
    // Older collectors could create that directory themselves, with only run.log and host.txt.
    const products = localName === "fullstack" ? ["browser.json"] : ["ops.json", "ssr.json", "dashboard.json", "summary.json"];
    for (const name of products) {
      const file = lstatSync(join(extracted, name), { throwIfNoEntry: false });
      if (!file?.isFile() || !file.size) {
        throw new Error(`Browser producer evidence is missing or unusable (${localName}/${name})`);
      }
    }
  }
};
const publishDownload = (/** @type {Download} */ { extracted, local, result }, /** @type {string} */ label) => {
  renameSync(extracted, result);
  syncDirectory(local);
  syncDirectory(here);
  console.log(`${label} in ${result}`);
};
const discardExtraction = (/** @type {Download} */ { extracted }) => {
  if (lstatSync(extracted, { throwIfNoEntry: false })) rmSync(extracted, { recursive: true, force: true });
};
const downloadAll = async (/** @type {string} */ label, publish = false) => {
  if (suite === "fullstack") {
    const download = await downloadArchive(suiteDir, "fullstack");
    const { archive, extracted, result } = download;
    console.log(`${label} archive kept at ${archive}`);
    // Never overlay an earlier replay directory, even if this archive proves a fresh count.
    const id = watchedEnd && countFinish(progressLine(watchedEnd.progress));
    try {
      unpackDownload(download);
      const hash = createHash("sha256");
      for await (const bytes of createReadStream(join(extracted, "run.log"))) hash.update(bytes);
      if (hash.digest("hex") !== watchedEnd?.logDigest) throw new Error("archived Fullstack log differs from the watch");
      if (!publish || !id || lstatSync(result, { throwIfNoEntry: false })) return false;
      const count = checkCountCollection(extracted, id);
      if (!count) return false;
      // Unadmitted rows belong only in the retained archive, not beside a published summary.
      if (!count.rows) rmSync(join(extracted, COUNT_OUTPUT), { force: true, recursive: true });
      for (const name of [COUNT_RECEIPT, "summary.json", COUNT_OUTPUT]) {
        const file = join(extracted, name);
        if (lstatSync(file, { throwIfNoEntry: false })?.isFile()) syncFile(file);
      }
      syncDirectory(extracted);
      // An unloaded unit can look identical after a short intervening invocation.
      if (!endedNow(true) || lstatSync(result, { throwIfNoEntry: false })) return false;
      publishDownload(download, label);
      return true;
    } finally {
      discardExtraction(download);
    }
  }
  // Browser has two downloads. Stage both before validating custody or publishing either.
  const downloads = [await downloadArchive(suiteDir, suite === "live" ? "live" : "fullstack")];
  let published = false;
  try {
    if (suite === "browser") downloads.push(await downloadArchive("/bench/bench/browser", "browser"));
    for (const download of downloads) unpackDownload(download);
    if (!endedNow(true) || downloads.some(({ result }) => lstatSync(result, { throwIfNoEntry: false }))) return false;
    try {
      for (const download of downloads) publishDownload(download, label);
    } catch (error) {
      if (suite === "browser") console.log("Browser publication did not complete; reconcile both destinations against the kept archives before publishing again");
      throw error;
    }
    published = true;
    return true;
  } finally {
    for (const download of downloads) {
      discardExtraction(download);
      if (!published) console.log(`${label} archive kept at ${download.archive}`);
      else {
        remove(download.archive);
        try { rmdirSync(download.stage); } catch (e) { console.log(`could not remove ${download.stage}: ${/** @type {any} */ (e).code}`); }
      }
    }
  }
};
// The ended unit snapshot and (Fullstack only) comparable progress read, or null if either
// could not be confirmed.
const readEnded = (allowUnreadableProgress = false, requireBootFence = false) => {
  if (requireBootFence && !collectionToken) return null;
  const bootProof = requireBootFence && collectionToken ? installedStartFence(collectionToken, unitName, unitOptions()) + "\n" : "";
  const script = `${unitSnapshot(unitName)}\nbefore=$(snap) || exit 1\n${bootProof}${suite === "fullstack" ? progressRead : ""}after=$(snap) || exit 1\nprintf '%s\\n%s\\n' "$before" "$after"`;
  const options = { quiet: true, allowFail: true };
  const r = collectionToken
    ? remote(`${collectionFence(lock, collectionToken, unitName)}\n${script}`, 2, options)
    : ssh(script, options);
  if (r.status !== 0) {
    if (requireBootFence && r.status === 79) console.log("could not prove the installed unit is fenced from a boot start; normal publication and deletion refused");
    return null;
  }
  const lines = String(r.stdout ?? "").replaceAll("\r", "").split("\n");
  const progress = suite === "fullstack" ? progressRecord(lines.shift()) : null;
  if (suite === "fullstack" && progress === null && !allowUnreadableProgress) return null;
  const [before = "", after = ""] = lines;
  return snapshotsEnded(before, after) ? { snapshot: before.trim(), progress } : null;
};
const sameEnd = (/** @type {End | null} */ a, /** @type {End | null} */ b) =>
  a !== null && b !== null && a.snapshot === b.snapshot && a.progress === b.progress;
// After watch sees a Fullstack end, every subsequent observation, including error recovery
// and the final deletion check, must confirm that same finish and snapshot. Once lost, a
// later matching read cannot restore the original collector's permission.
const endedNow = (requireBootFence = false) => {
  if (lostEnd) return null;
  const seen = readEnded(false, requireBootFence);
  if (watchedEnd && !sameEnd(watchedEnd, seen)) { lostEnd = true; return null; }
  return seen;
};
// How to delete a droplet this run created and leaves, once its round has ended.
const deleteHint = () => dropletId && !keep ? ` (droplet ${dropletId}: once round ${round} has ended there, retry collection with node bench/fullstack/droplet.mjs ${round} --collect${suite === "fullstack" ? "" : ` --suite ${suite}`}; if automatic deletion is refused, verify and retire that exact host separately)` : "";
// Whether the round still reads as `seen`, its original end, after `what` was read
// from the droplet: the droplet is destroyed only then. Otherwise it is left, and this says why.
const stillEnded = (/** @type {End | null} */ seen, /** @type {string} */ what, forDelete = false) => {
  const now = seen === null ? null : endedNow(forDelete);
  if (sameEnd(now, seen)) return true;
  console.log(`${unitName} on the droplet at ${host} could not be confirmed ended after ${what}, as it read before (inactive or failed with no job queued, in two snapshots that agree, the same as before): ${now === null ? "it is not ended now, or could not be read" : "it changed since"}, so the droplet is left as it is${deleteHint()}`);
  return false;
};

// The watched unit can look inactive while a second controller is provisioning. Recheck
// terminal state under an exclusive reservation before collecting any files.
const reserveCollection = (/** @type {End | null} */ end) => {
  if (!collectionToken) {
    const token = `${COLLECTION_OWNER_PREFIX}${randomUUID()}`;
    const r = remote(takeLaunch(lock, token), 2, { quiet: true, allowFail: true });
    if (r.status !== 0) {
      console.log(`standalone collection refused on the droplet at ${host}: could not confirm exclusive host custody (exit ${r.status}). Nothing is downloaded or deleted; check the current and legacy reservations before retrying.`);
      process.exitCode = 3;
      return false;
    }
    collectionToken = token;
  }
  watchedEnd ??= end;
  // Retain a diagnostic archive if the unit agrees but progress could not be read.
  // Only this admission read allows that; publication and deletion do not.
  if (suite === "fullstack" && end?.progress === null && sameEnd(end, readEnded(true))) {
    lostEnd = true;
    return true;
  }
  if (stillEnded(end, "taking the collection reservation")) {
    if (endedNow(true)) return true;
    // An unfenced but still ended legacy unit is useful for diagnostics only. Never restore
    // this invocation's publication/deletion authority after admitting that earlier gap.
    if (sameEnd(end, readEnded(true))) return true;
  }
  process.exitCode = 3;
  return false;
};

// Releases this controller's lock on the droplet (round.mjs, releaseLaunch; others are left),
// or says how to remove it.
const releaseLock = async (/** @type {string} */ token) => {
  try {
    await retry(3, () => remote(releaseLaunch(lock, token), 2, { quiet: true }));
    lockHeld = false;
  } catch (e) {
    console.log(`could not release the launch lock ${lock} on the droplet at ${host} (${String(/** @type {any} */ (e).message).split("\n")[0]}): once no droplet.mjs is launching there and no standalone benchmark unit is running or queued, remove it with ssh root@${host} rm ${lock}`);
  }
};
// Creates the droplet, provisions it, uploads this working tree, builds the images and starts the
// round under its unit.
const launch = async () => {
  // A round without its items would fail every page (browser-4 started an item API that exited
  // at once, and each app waited out its start); refusing here costs no droplet.
  const fixture = join(here, "fixtures", "items.json");
  const noFixture = fixtureError(suite, suite === "live" ? null : existsSync(fixture) ? readFileSync(fixture, "utf8") : null);
  if (noFixture) throw new Error(noFixture);
  if (!host) {
    const key = flag("ssh-key");
    if (!key) throw new Error("--ssh-key <DigitalOcean key id> is required to create a droplet");
    // A tag only this run's droplet has: after a failed create, a droplet carrying it is certainly
    // this run's, whatever else was created meanwhile.
    runTag = `corten-bench-run-${Date.now().toString(36)}-${process.pid}`;
    // A droplet already named so (a --keep run's, or a round still running) is never reused or,
    // below, mistaken for this one.
    if (tagged().some(([, n]) => n === name)) throw new Error(`a corten-bench droplet named ${name} already exists: collect or delete it, or pick another round`);
    // The round script refuses fewer than 16 vCPUs too; refusing here costs no droplet. A slug whose
    // count this cannot read (not c-N, c2-N or ..-Nvcpu-..) is left to that check.
    const slug = flag("size", size) ?? size;
    const vcpus = Number(/^c2?-(\d+)$/.exec(slug)?.[1] ?? /-(\d+)vcpu-/.exec(slug)?.[1] ?? NaN);
    if (edged && vcpus < 16) throw new Error(`--size ${slug} has ${vcpus} vCPUs: the matched tier needs 16 (the edge on 4-9, k6 on 10 and up)`);
    createUnconfirmed = true;
    const created = run("doctl", ["compute", "droplet", "create", name, "--size", slug, "--region", flag("region", "sfo2") ?? "sfo2",
      "--image", "ubuntu-24-04-x64", "--ssh-keys", key, "--tag-names", `corten-bench,${runTag}`, "--wait", "--format", "ID,PublicIPv4", "--no-header"], { quiet: true, allowFail: true, timeout: 10 * minute });
    const allocation = created.status === 0 ? /^([1-9]\d*)(?:[ \t]+(\S+))?$/.exec(created.stdout.trim()) : null;
    if (!allocation) {
      // The droplet may exist even though the call failed or timed out. Identify it for the
      // operator, but we have no host custody for an automatic deletion.
      const ours = run("doctl", ["compute", "droplet", "list", "--tag-name", runTag, "--format", "ID", "--no-header"], { quiet: true, allowFail: true, timeout: minute });
      const ids = ours.status === 0 ? ours.stdout.split("\n").map((l) => l.trim()).filter(Boolean) : [];
      if (ids.length === 1 && /^[1-9]\d*$/.test(ids[0])) dropletId = ids[0];
      console.log(`create not confirmed; retaining ${runTag} for reconciliation: doctl compute droplet list --tag-name ${runTag}`);
      const reason = created.status === 0 ? "create returned no usable allocation identity" : String(created.error?.message ?? created.stderr).trim();
      throw new Error(`could not confirm creation of droplet ${name}: ${reason}`);
    }
    [, dropletId, host] = allocation;
    createUnconfirmed = false;
    // --wait can return before the droplet has its public address (seen on 2026-10-31).
    for (let i = 0; i < 30 && !host; i += 1) {
      await sleep(10_000);
      host = run("doctl", ["compute", "droplet", "get", String(dropletId), "--format", "PublicIPv4", "--no-header"], { quiet: true, allowFail: true, timeout: minute }).stdout?.trim();
    }
    if (!host) throw new Error(`droplet ${dropletId} has no public address after five minutes`);
    console.log(`droplet ${dropletId} at ${host}`);
    await answers(30);
  }

  // From here until the round's unit has started, this launch holds the host's launch lock on the
  // droplet (round.mjs, launchLock): another launch on this host refuses there, and every step
  // below that changes the droplet first checks the lock is still this one's (but the upload, which
  // only writes to this launch's separate staging directory). An ordinary pre-start failure keeps it
  // through any deletion of a created droplet. After a live interrupt or unacknowledged start,
  // the lock is left with instructions to check and reconcile it.
  const token = `${hostname().replace(/[^A-Za-z0-9._-]/g, "_")}-${process.pid}-${randomUUID()}`;
  const owns = ownsLaunch(lock, token);
  let started = false;
  let uploadStage = "";
  let localStage = "";
  const discardUpload = () => {
    if (!localStage) return;
    process.off("exit", discardUpload);
    remove(join(localStage, "src.tgz"));
    try { rmdirSync(localStage); } catch (e) { console.log(`could not remove ${localStage}: ${/** @type {any} */ (e).code}`); }
    localStage = "";
  };
  try {
    lockHeld = true;
    // A round of this name already there (a reused droplet): its unit is disabled and stopped, and
    // must then be known not to start at boot and to have nothing left running, or the launch
    // fails. Then, before anything that round left is removed (its progress file below, or all of
    // /bench), read the journals as run-all.mjs does at startup: an unfinished count or build may
    // have left a perf or Docker work. Removing its journal would leave run-all.mjs nothing to
    // refuse on. Read all full-stack journals whatever the suite, as every suite can replace /bench.
    // A lock another launch holds is not tried again.
    const progressFile = `/bench/bench/fullstack/results-${round}.progress`;
    const check = relaunchCustody(unitName, progressFile);
    const custody = /** @type {{ stdout?: string }} */ (await custodyStep(() => retry(3, () => remote(`${takeLaunch(lock, token)}\n${check}`, 2, { quiet: true }), lockHeldElsewhere)));
    const refused = relaunchError(String(custody.stdout ?? ""));
    if (refused) {
      custodyRefused = true;
      progressRefusal = refused;
      mayDestroy = false;
      throw new Error(`round ${round} may not start on the droplet at ${host}: ${refused}. Start it on a new droplet, or, for a count or build step that started in this boot, reboot this one first (a new boot ID)`);
    }

    console.log("provisioning");
    await custodyStep(() => retry(2, () => remote(owns + "\n" + [
      "cloud-init status --wait >/dev/null",
      // No package updates during the round: r8's droplet installed a new kernel while it ran
      // (#466), so a power cycle came back on a kernel `perf` was not installed for, and an apt run
      // takes CPU and memory from what is being measured. Then wait for an apt run already started
      // (both services are oneshot: a unit ordered after them starts when they finish).
      "(systemctl disable --now apt-daily.timer apt-daily-upgrade.timer >/dev/null 2>&1 || true)",
      "timeout 900 systemd-run --quiet --property=After=apt-daily.service --property=After=apt-daily-upgrade.service --wait /bin/true",
      // A droplet that locks up restarts itself: a CPU stuck in the kernel (r8's soft lockup) or an
      // RCU stall panics the kernel, which reboots ten seconds later; and where the kernel has the
      // software watchdog, a droplet whose systemd runs nothing for five minutes is rebooted.
      write("/etc/sysctl.d/90-corten-bench.conf", "kernel.softlockup_panic = 1\nkernel.panic_on_rcu_stall = 1\nkernel.panic = 10\n"),
      "sysctl -q -p /etc/sysctl.d/90-corten-bench.conf",
      `(modprobe softdog && ${write("/etc/modules-load.d/corten-bench.conf", "softdog\n")} && mkdir -p /etc/systemd/system.conf.d && ${write("/etc/systemd/system.conf.d/corten-bench.conf", "[Manager]\nRuntimeWatchdogSec=5min\n")} && systemctl daemon-reexec || echo "no software watchdog")`,
      "command -v docker >/dev/null || curl -fsSL https://get.docker.com | sh >/dev/null",
      "command -v node >/dev/null || (curl -fsSL https://deb.nodesource.com/setup_24.x | bash - >/dev/null && apt-get install -y -qq nodejs >/dev/null)",
      "command -v perf >/dev/null || apt-get install -y -qq linux-tools-common linux-tools-$(uname -r) >/dev/null",
      // bench/browser renders its Corten pages with a small Rust program (gen/).
      ...(suite === "browser"
        ? ["command -v cc >/dev/null || apt-get install -y -qq build-essential >/dev/null", "command -v cargo >/dev/null || (curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null)"]
        : []),
    ].join(" && "), 30), lockLost));

    const from = flag("from");
    const resumeFullstack = Boolean(from && suite === "fullstack" && !dropletId);
    const buildStamp = `${suiteDir}/.build-source`;
    let sourceHash = "";
    if (resumeFullstack) {
      const saved = /** @type {{ stdout?: string }} */ (await custodyStep(() =>
        remote(`${owns}\ncat -- ${buildStamp} 2>/dev/null || true`, 2, { quiet: true }), lockLost));
      sourceHash = String(saved.stdout ?? "").trim();
      if (!/^[a-f0-9]{64}$/.test(sourceHash)) throw new Error("Cannot resume without a stamped source upload on the droplet; start a new round");
    }
    // Going on from a step keeps the earlier results, so the passes are theirs (run-ssr.mjs wrote
    // them): a relaunch that forgets --passes runs as many, and one that names another count stops.
    if (from && suite === "fullstack") {
      const kept = ssh(`cat ${suiteDir}/results/${round}/fixture/passes.json 2>/dev/null || true`, { quiet: true, allowFail: true }).stdout?.trim();
      const earlier = kept ? passesOf(String(JSON.parse(kept).passes)) : null;
      if (earlier !== null && args.includes("--passes") && earlier !== passes) throw new Error(`round ${round}'s results were run with ${earlier} passes, not ${passes}: start the round again, or go on with --passes ${earlier}`);
      if (earlier !== null) passes = earlier;
    }
    const env = envFor(passes, resumeFullstack);
    if (!resumeFullstack) {
      console.log("uploading the working tree");
      const stage = `/bench.fullstack-stage-${randomUUID()}`;
      const results = join(here, "results");
      mkdirSync(results, { recursive: true });
      // The upload excludes results, so neither this archive nor another launch's enters it.
      localStage = mkdtempSync(join(results, ".upload-"));
      process.once("exit", discardUpload);
      const tarball = join(localStage, "src.tgz");
      try {
        // Not the droplet's own source archive, stamp or results, nor a round's progress or log.
        run("tar", ["-czf", tarball, "--exclude=target", "--exclude=node_modules", "--exclude=./src.tgz", "--exclude=./bench/fullstack/results", "--exclude=./bench/fullstack/diagnostics", "--exclude=./bench/live/results", "--exclude=./bench/browser/results", "--exclude=./bench/browser/out", ...roundOutputTarArgs, "--exclude=./bench/fullstack/.build-source", "--exclude=./.git", "-C", repo, "."], { timeout: 5 * minute });
        const listed = run("tar", ["-tzf", tarball], { quiet: true, timeout: 5 * minute }).stdout.split("\n").filter(hostOnlyFile);
        if (listed.length) throw new Error(`the upload holds ${listed.map((m) => m.trim()).join(", ")}, which only a droplet's round writes: remove it from the working tree, or exclude it`);
        uploadStage = stage;
        await custodyStep(() => retry(3, () => remote(`${owns}\nmkdir -p -m 700 -- ${quote(stage)}`, 2, { quiet: true }), lockLost));
        await retry(3, () => scp(tarball, `root@${host}:${stage}/src.tgz`));
      } finally { discardUpload(); }
    }
    if (from) {
      resumeSetup = "clearing";
      mayDestroy = false;
    }
    // Check the unit and progress again while excluding direct builds. Install a complete tree
    // and its source stamp together, or keep the retained source and clear just this journal.
    // renameSync refuses cross-device moves rather than copying a partial tree into /bench.
    const swap = `import { renameSync } from "node:fs";
const [checkout, staged, previous] = process.argv.slice(1);
let moved = true;
try { renameSync(checkout, previous); }
catch (e) { if (e.code !== "ENOENT") throw e; moved = false; }
try { renameSync(staged, checkout); }
catch (e) { if (moved) renameSync(previous, checkout); throw e; }`;
    const noDirectBuild = noPendingDirectBuild("/bench/bench/fullstack/results");
    const archive = quote(`${uploadStage}/src.tgz`);
    const checkStamp = `test "$(cat -- ${buildStamp})" = ${sourceHash}`;
    const prepare = resumeFullstack ? undefined : [
      `tree=$(mktemp -d ${quote(`${uploadStage}/tree-XXXXXXXXXX`)})`,
      ...(suite === "fullstack" ? [`build_source=$(sha256sum -- ${archive})`] : []),
      `tar -xzf ${archive} -C "$tree"`,
      ...(suite === "fullstack" ? ['printf "%s\\n" "${build_source%% *}" > "$tree/bench/fullstack/.build-source"'] : []),
      `ln -- ${archive} "$tree/src.tgz"`,
    ].join(" && ");
    // A fresh upload with --from must still preserve an existing log for the resume fence.
    // Copy it only after the final custody check and before replacing the checkout.
    const preserveLog = from ? `[ ! -L ${quote(log)} ] && { [ ! -e ${quote(log)} ] || { [ -f ${quote(log)} ] && cp -- ${quote(log)} "$tree/${log.slice("/bench/".length)}"; }; } && ` : "";
    const clear = resumeFullstack ? `${checkStamp} && rm -f ${suiteDir}/results-${round}.progress` :
      `${preserveLog}node --input-type=module -e ${quote(swap)} -- /bench "$tree" ${quote(`${uploadStage}/previous`)}`;
    const checkedClear = clearAfterCustody({ lock, token, custody: relaunchCustody(unitName, progressFile, { observe: true }), expected: String(custody.stdout ?? ""), prepare, clear });
    const install = uploadStage ? `(${checkedClear}) && rm -rf -- ${quote(uploadStage)}` : checkedClear;
    await custodyStep(() => retry(3, () => remote(withBuildCustody("/bench", `${noDirectBuild}\n${install}`), uploadStage ? 15 : 2, { quiet: true }), lockLost));
    uploadStage = "";

    console.log("building the images");
    const fullstackImages = (/** @type {string[]} */ names) => names.filter((app) => app !== "corten").map((app) => `docker ${buildArgs(app, tier).join(" ")}`);
    // The network's `|| true` is in parentheses: bare, in this chain of &&s it would take any
    // failure before it (a docker build that failed) as success, and the round would start.
    await custodyStep(() => retry(2, () => remote(owns + "\n" + (suite === "live"
      ? [
        "cd /bench",
        "docker build -q -f bench/live/apps/corten/Dockerfile -t cb-live-corten .",
        ...fullstackImages(Object.keys(live)),
        "(docker network create rustbench >/dev/null 2>&1 || true)",
      ].join(" && ")
      : [
        "cd /bench",
        ...(resumeFullstack ? [checkStamp] : []),
        "npm ci --silent && npx playwright install --with-deps chromium >/dev/null",
        ...(suite === "browser" ? ["(cd bench/browser && npm ci --silent)"] : []),
        "docker build -q -f examples/card-market/Dockerfile -t cb-corten .",
        ...fullstackImages(only ?? Object.keys(apps)),
        "(docker network create rustbench >/dev/null 2>&1 || true)",
        // The browser suite's run-all.mjs runs attended and expects the item API (fullstack's
        // unattended run-all.mjs starts it itself).
        ...(suite === "browser" ? ["(docker rm -f item-api >/dev/null 2>&1; docker run -d --name item-api --network rustbench --cpuset-cpus 2-3 -v /bench/bench/fullstack:/b:ro node:26.13.1-trixie-slim@sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067 node /b/item-api/server.mjs /b/fixtures/items.json >/dev/null)"] : []),
      ].join(" && ")), 90), lockLost));

    // The round, as a script its unit runs. Only a full-stack round starts again at boot.
    const command = {
      live: `node run.mjs ${round}; node summarize.mjs ${round}; echo all done`,
      // The browser step alone, not the builds after it (browserSuite in round.mjs says why).
      browser: standaloneBrowserCommand("/bench", round),
      fullstack: `exec node run-all.mjs ${round} 10 ${from ?? steps[0]} --unattended`,
      // Each app's phases run against a freshly started app; the step needs no load generator.
      harden: `node harden.mjs ${only ? only.join(",") : "all"} ${round} && echo all done`,
    }[suite];
    const configureRound = () => remote(owns + "\n" + [
      // This source belongs to the controller; --from must not use the resumed checkout's guard.
      write(countProgressPath, readFileSync(join(here, "count-progress.mjs"), "utf8")),
      write(launchGuardPath, launchGuard({ token })),
      // The matched tier's edge has cores 4-9, so its round needs 16 vCPUs, or k6 gets too few.
      write(roundScript, `cd ${suiteDir}\n${edged ? 'if [ "$(nproc)" -lt 16 ]; then echo "round failed: the matched tier needs 16 vCPUs (the edge on 4-9, k6 on 10 and up), this host has $(nproc)"; exit 1; fi\n' : ""}export ${env}\n${command}\n`),
      // The full comparison's calls have their own limits and its builds a budget (round.mjs: they
      // fit in hoursFor(passes) together); the unit's limit is a backstop. live and browser take about an hour.
      write(`/etc/systemd/system/${unitName}.service`, unit(unitOptions())),
      // A resumed unit may start at boot before the explicit start call.
      from ? fenceResumeLog(lock, token, log) : `: > ${log}`,
      "systemctl daemon-reload",
      suite === "fullstack" ? `systemctl enable --quiet ${unitName}` : "true",
    ].join(" && "), 2);
    if (from) {
      // Once sent, enable could have run even if this command fails or times out. Do not
      // collect, destroy or append a second boundary on that uncertainty. Even a definite
      // refusal can leave the old log as the only evidence after clearing progress.
      resumeSetup = "enabling";
      configureRound();
      resumeSetup = null;
    } else {
      await custodyStep(() => retry(3, configureRound, lockLost));
    }
    // The start runs once, under the same flock as the other steps, after the lock check (round.mjs,
    // startUnit), and says it has settled only when systemctl's start succeeded after readiness.
    // Any other return
    // may only have lost systemd's reply while the job goes on, and nothing read afterwards can tie
    // the unit's state to this start; so may a dropped connection, its time limit or no turn at the
    // flock. Such a start may still be starting the round: it is not tried again, and the lock and
    // the droplet stay (below). A start that settled but whose unit was then not read as active (the
    // round already ended, or the check or its connection failed) can no longer run: it is watched
    // as a started round is, and collected from or destroyed only once the watch has seen it end. A
    // lost lock (exit 4) started nothing, and is refused (custodyRefused).
    mayDestroy = false;
    const begun = remote(startUnit(lock, token, unitName), 2, { quiet: true, allowFail: true });
    const out = String(begun.stdout ?? "");
    if (begun.status !== 0 && !lockLost(begun) && startSettled(out)) {
      process.stdout.write(out);
      startUnconfirmed = true;
      console.log(`the start of ${unitName} on the droplet at ${host} succeeded, but whether the unit was then active could not be confirmed (${String(begun.stderr ?? "").trim() || `exit ${begun.status}`}): round ${round} is watched until it has ended, and only then collected from or its droplet destroyed`);
    } else if (begun.status !== 0) {
      if (out) process.stdout.write(out);
      startUnknown = !lockLost(begun) && !startSettled(out);
      throw Object.assign(new Error(`the start of ${unitName} failed: ${String(begun.stderr ?? "").trim() || `exit ${begun.status}`}${startUnknown ? " (it was not acknowledged: systemctl start did not succeed, or its answer did not come back, and a start job may still be running)" : ""}`), { status: begun.status, unknown: startUnknown });
    }
    started = true;
  } catch (e) {
    if (uploadStage) console.log(`source staging may remain on the droplet at ${uploadStage}; retain it until the installed checkout is confirmed`);
    // A step that failed has ended there (a remote step's limit there is shorter than its limit
    // here), and release runs under the same flock as remote steps, after any still running. A
    // An unacknowledged start or incomplete resume setup keeps the launch reservation. A custody step
    // with no answer, or no turn at the flock, is refused as one that refused there is.
    if (!startUnknown && !resumeSetup && (lockLost(e) || lockHeldElsewhere(e) || custodyUnconfirmed !== null)) {
      custodyRefused = true;
      mayDestroy = false;
    }
    if (startUnknown) console.log(`the start of ${unitName} on the droplet at ${host} was not acknowledged, so whether round ${round} is running is not known and the launch lock ${lock} is left there, as is the droplet (below). Check read-only with ssh root@${host} systemctl status ${unitName} and ssh root@${host} systemctl list-jobs, and do not run --collect until the unit is running, or no start job for it is queued and it is inactive or failed: --collect waits for the unit to read inactive or failed with no job queued for it, but a start still waiting its turn at the droplet's flock, not yet queued and can read as a stopped round. Once no droplet.mjs is launching there and no standalone benchmark unit is running or queued, remove the lock with ssh root@${host} rm ${lock}`);
    else if (!started && !resumeSetup) {
      if (dropletId && !keep && !custodyRefused) {
        // Keep the reservation across the handoff. Only the collection token excludes new direct
        // builds between the final remote check and DELETE. A lost reply authorizes neither.
        const next = `${COLLECTION_OWNER_PREFIX}${randomUUID()}`;
        const changed = remote(handoffToCollection(lock, token, next), 2, { quiet: true, allowFail: true });
        if (changed.status === 0) {
          collectionToken = next;
          watchedEnd = readEnded();
          mayDestroy = watchedEnd !== null;
        }
        if (!mayDestroy) {
          custodyRefused = true;
          custodyUnconfirmed = changed.status === 0
            ? "could not confirm the ended unit and collection reservation for failed-launch cleanup"
            : "could not confirm the handoff to collection for failed-launch cleanup; the reservation is retained";
        }
      } else await releaseLock(token);
    }
    throw e;
  } finally {
    discardUpload();
  }
  // Started: the lock has done its work. One left behind refuses the next launch until removed.
  await releaseLock(token);
  console.log(`running round ${round} on the droplet by itself (${{ live: "about an hour", browser: "about an hour", harden: `about eight minutes an app, for ${(only ?? Object.keys(apps)).length} (estimated: six phases of 45 to 90 seconds each and each app's start, from two apps locally)`, fullstack: passes > 1 ? `about ${Math.round(((only?.length ?? Object.keys(apps).length) * (25 + 16 * (passes - 1))) / 6) / 10} hours with ${passes} passes of each load phase (estimated: about twenty-five minutes an app for the first pass, its build included, and about sixteen for each pass after, its four sets of load phases; the unit stops at ${hoursFor(passes)})` : only || tier === "matched" ? `about twenty-five minutes an app, its build included, for ${(only ?? Object.keys(apps)).length} (estimated: r14's eighteen apps averaged 21, and aot1's three, one without pages, took 42 minutes with no build step)` : "about six and a half hours, the builds included (r14's eighteen apps took 6.3 from cold start to the summary)" }[suite]})`);
};

// Finds the droplet of a round started earlier, by its name.
const find = () => {
  if (host) return;
  const ours = tagged().filter(([, n]) => n === name);
  if (ours.length !== 1) throw new Error(ours.length ? `${ours.length} corten-bench droplets are named ${name}` : `no corten-bench droplet is named ${name}`);
  [[dropletId, , host]] = ours;
  const tags = run("doctl", ["compute", "droplet", "get", String(dropletId), "--format", "Tags", "--no-header"], { quiet: true, allowFail: true, timeout: minute }).stdout ?? "";
  runTag = tags.split(/[\s,]+/).find((t) => t.startsWith("corten-bench-run-")) ?? null;
  console.log(`droplet ${dropletId} at ${host}`);
};

// Waits for the round to end ("finished" or "stopped"), or with `once` (--collect), returns
// "running" as soon as it knows the round is going on, or "unknown" when its unit's state or job
// queue could not be read; with the end it observed (null otherwise). The round
// has ended only when its unit reads inactive or failed with no job queued for it in two snapshots
// that agree, each one query (round.mjs, snapshotsEnded), one taken before the log is read and one
// after: until then nothing is collected or destroyed, whatever the log says. A state and a job
// queue read in two queries could tear: a start that completed between them read as inactive with
// nothing queued while the unit was active. The log only says how a round ended, not whether its
// unit is still active. A resumed full-stack round uses only the log after its latest start boundary.
// A watch that loses contact for `stall` cannot distinguish a hung host from a transport fault
// or confirm exclusive custody. It gives up without attempting an out-of-band reboot.
const watch = async (/** @type {boolean} */ once) => {
  const readLog = suite === "fullstack" ? summarizeRoundLog(log) : `cat ${log} 2>/dev/null\necho`;
  let shown = 0;
  let silentSince = /** @type {number | null} */ (null);
  let silentPolls = 0;
  let stopped = 0;
  let unreadableSaid = false;
  for (let poll = 0; ; poll += 1) {
    if (poll) await sleep(minute);
    // Seconds since boot, a snapshot of the unit (its state and queued job from one query, or
    // "unreadable"), the log, and a second snapshot, last: the log is read between the two.
    const r = ssh(`${unitSnapshot(unitName)}\nbefore=$(snap) || before=unreadable\necho "$(cut -d. -f1 /proc/uptime)"\necho "before $before"\n${suite === "fullstack" ? progressRead : ""}${readLog}\nafter=$(snap) || after=unreadable\necho "after $after"\ntrue`, { quiet: true, allowFail: true });
    if (r.status === 0) {
      silentSince = null;
      silentPolls = 0;
      const all = r.stdout.replaceAll("\r", "").split("\n");
      while (all.length && all.at(-1) === "") all.pop();
      const [uptime = "", beforeLine = "", ...rest] = all;
      const afterLine = rest.pop() ?? "";
      const report = suite === "fullstack" ? /^log complete ([01]) ([01]) (\d+) ([0-9a-f]{64})$/.exec(rest.pop() ?? "") : null;
      const progress = suite === "fullstack" ? progressRecord(rest.shift()) : null;
      const last = progressLine(progress);
      const id = countFinish(last);
      const failed = /^\S+ failed$/.test(last);
      const before = beforeLine.startsWith("before ") ? beforeLine.slice(7) : "unreadable";
      const after = afterLine.startsWith("after ") ? afterLine.slice(6) : "unreadable";
      const rows = Number(report?.[3]);
      const complete = report !== null && Number.isSafeInteger(rows) && rest.length === Math.min(rows, logPreviewRows);
      const text = suite === "fullstack" ? "" : rest.join("\n");
      const lines = suite === "fullstack" ? (complete ? rest : [])
        : text.split("\n").filter((l) => /^\d{4}-|step failed|step \S+ skipped|all done|round failed|browser suite|^\|/.test(l));
      const total = complete ? rows : lines.length;
      const from = Math.max(0, lines.length - (total - shown), once ? lines.length - 8 : 0);
      for (const l of lines.slice(from)) console.log(l);
      if (suite !== "fullstack" || complete) shown = total;
      const unreadable = !parseSnapshot(before) || !parseSnapshot(after);
      const ended = snapshotsEnded(before, after);
      const end = { snapshot: before.trim(), progress, ...(complete ? { logDigest: report[4] } : {}) };
      if (ended && suite === "fullstack" && !complete) return { state: "log-unreadable", end: null };
      const done = suite === "fullstack" ? report?.[1] === "1" : doneMarker.test(text);
      if (ended && !failed && (id || done)) return { state: "finished", end };
      // The unit has ended and the round did not finish. A full-stack round's droplet that
      // restarted less than five minutes ago may not have started the unit again yet, and the unit
      // may be between states, so this has to hold for three polls.
      stopped = ended && (suite !== "fullstack" || Number(uptime) > 300) ? stopped + 1 : 0;
      const logFailed = suite === "fullstack" ? report?.[2] === "1" : /round failed/.test(text);
      if (stopped >= 3 || (stopped && (failed || logFailed))) return { state: "stopped", end };
      if (once && !stopped) return { state: unreadable ? "unknown" : "running", end: null };
      if (unreadable && !unreadableSaid) console.log(`the state of ${unitName} or its queued job could not be read (${before}; ${after}): round ${round} is watched until it reads as ended`);
      unreadableSaid = unreadable;
      continue;
    }
    silentSince ??= Date.now();
    silentPolls += 1;
    if (Date.now() - silentSince < stall || silentPolls < 3) continue;
    throw new Error(`the droplet at ${host} did not answer the watch; this controller has no authority to reboot it`);
  }
};

let watching = false;
try {
  if (collect || attach) {
    mayDestroy = false;
    find();
  } else {
    await launch();
    if (detach) {
      leftRunning();
      process.exit(0);
    }
  }
  watching = true;
  const { state, end } = await watch(collect);
  if (suite === "fullstack" && end) watchedEnd = end;
  // The watch has seen the round end: a start whose unit was not then read as active is settled.
  if (state === "finished" || state === "stopped") startUnconfirmed = false;
  if (state === "log-unreadable") {
    console.log(`could not read the complete log for round ${round}; nothing is downloaded or destroyed`);
    leftRunning();
    process.exitCode = 3;
  } else if (state === "running" || state === "unknown") {
    console.log(state === "running" ? `round ${round} is still running` : `whether round ${round} has ended is not known: the state of ${unitName} or its job queue could not be read, so nothing is downloaded or destroyed`);
    leftRunning();
    process.exitCode = 3;
  } else if (reserveCollection(end)) {
    // The droplet goes only once its results are here: a download that fails leaves it for the
    // next --collect.
    if (state === "finished") {
      console.log("downloading the results");
      const published = await downloadAll("results", true);
      if (!published) {
        console.log(suite === "fullstack"
          ? "Fullstack result not published: missing or different count admission, changing unit, or occupied destination"
          : "result not published: unconfirmed custody or occupied destination");
        process.exitCode = 1;
      }
      // A finished round keeps its summaries as files and its raw output in one archive (pack.mjs).
      // A failure there leaves the files as downloaded and the droplet's fate as it was.
      // harden.mjs prints the marker only when every phase ran and its file was written; a download
      // without the file is not a finished hardening round.
      if (suite === "harden" && !existsSync(join(fullstackResults, round, "hardening.json"))) {
        console.log(`${join(fullstackResults, round, "hardening.json")} did not come down with the round`);
        process.exitCode = 1;
      }
      if (suite === "fullstack" && published) {
        try {
          console.log(`${round}: ${pack(join(here, "results", round))} raw files in ${ARCHIVE}`);
        } catch (e) {
          console.log(`could not pack the raw results (${String(/** @type {any} */ (e).message).split("\n")[0]}): node bench/fullstack/pack.mjs ${round}`);
          process.exitCode = 1;
        }
        // Whether Corten's numbers have drifted across the full rounds (trend.mjs; "DRIFT" lines
        // name what has), written to the round's trend.json. Only a full round (r<n>) has one.
        // A trend that could not be made (a baseline missing, a commit not in this clone) fails the
        // collect, as a pack that could not be made does, so automation keyed on the exit sees it.
        if (/^r\d+$/.test(round) && run("node", [join(here, "trend.mjs"), round], { allowFail: true, timeout: minute }).status !== 0) {
          console.log(`could not write the trend: node bench/fullstack/trend.mjs ${round}`);
          process.exitCode = 1;
        }
      }
    } else {
      // A round that stopped short keeps what it measured.
      console.log("the round stopped before it finished; downloading what it has");
      await downloadAll("partial results (the round did not finish)");
      process.exitCode = 1;
    }
    // The watch saw the unit ended before its log was read and after; it goes only if it still
    // reads so once the results are down.
    if (stillEnded(end, "the download")) mayDestroy = true;
    else {
      leftRunning();
      process.exitCode = 3;
    }
  }
} catch (e) {
  // After a lost Fullstack watch, a unit-only read is not enough to collect or retire the host.
  // For other suites a run that waits for its round and cannot go on can keep what it measured
  // and destroy the droplet if the same unit reads ended before and after the download (below).
  // If the download fails too, the droplet stays for a --collect. A start not acknowledged may have
  // started the round, which goes on by itself, and so may a start that succeeded whose round the
  // watch has not seen end: the droplet is left for a --collect. A launch refused for its custody
  // (another launch holds or took the lock, the round's unit could not be confirmed stopped, or its
  // unit or progress file changed) collects nothing, which would land beside another launch's, and
  // leaves the droplet to it; so does one whose custody step got no answer or no turn at the flock,
  // which may have refused there.
  if (custodyRefused) {
    const why = custodyUnconfirmed !== null
      ? `a step that checks its lock ${custodyUnconfirmed}, so whether another launch holds or took its lock, or the round's unit or progress file changed after its custody check, is not known, and it is taken as refused`
      : progressRefusal ?? "another launch holds or took its lock, or the round's unit or the host's progress journals could not be confirmed unchanged and safe to clear";
    console.log(`round ${round}'s launch on the droplet at ${host} was refused: ${why}. Nothing is downloaded from that droplet and it is left as it is${dropletId && !keep && !progressRefusal ? ` (droplet ${dropletId}: once no launch or round is using it, delete it with doctl compute droplet delete ${dropletId} --force)` : ""}`);
    throw e;
  }
  // Only a round whose unit reads ended (inactive or failed with no job queued, in two snapshots
  // that agree) before the download and the same after it is downloaded from and destroyed: a
  // watch that lost the droplet for a while says nothing of whether the round is still running.
  if (suite !== "fullstack" && watching && !collect && !collectionToken && !mayDestroy && !resumeSetup && !startUnknown && !startUnconfirmed) {
    const why = String(/** @type {any} */ (e).message).split("\n")[0];
    const seen = endedNow();
    if (seen === null) console.log(`the round could not go on (${why}), and ${unitName} on the droplet at ${host} could not be confirmed ended (inactive or failed with no job queued, in two snapshots that agree): it is not ended, or could not be read, so nothing is downloaded and the droplet is left as it is${deleteHint()}`);
    else if (reserveCollection(seen)) {
      console.log(`the round could not go on (${why}); ${unitName} reads ended, so downloading what it has`);
      try {
        await downloadAll("partial results (the round did not finish)");
        if (stillEnded(seen, "the download")) mayDestroy = true;
      } catch (d) {
        console.log(`could not download them: ${String(/** @type {any} */ (d).message).split("\n")[0]}`);
      }
    }
  }
  if (!mayDestroy) {
    if (dropletId && !watching && !resumeSetup && !startUnknown && !keep) console.log(`droplet ${dropletId} was not deleted; reconcile its exact host and reservation before cleanup`);
    else leftRunning();
  }
  throw e;
} finally {
  destroy();
  // If a deletion was attempted but not acknowledged, do not reopen the host to launch.
  if (collectionToken && !deleteDispatched) await releaseLock(collectionToken);
}
