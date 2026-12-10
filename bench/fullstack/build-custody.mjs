import { randomUUID } from "node:crypto";
import { closeSync, fsyncSync, lstatSync, mkdirSync, openSync, readdirSync, readFileSync, readlinkSync, renameSync, rmdirSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";
import { browserSuite, buildCustodyPrefix, COLLECTION_OWNER_PREFIX, FULLSTACK_BOOT_ID, JOURNALED_BUILD_ARG, launchLock, noPendingDirectBuild, PENDING_DIRECT_BUILD, quote, REBUILD_PENDING_PREFIX, REBUILD_PENDING_SUFFIX, STANDALONE_CHECKOUT } from "./round.mjs";

const busy = "another Fullstack process holds custody of this checkout";
export const ROUND_BUILD_TICKET = "BENCH_FULLSTACK_BUILD_TICKET";
export const ROUND_BUILD_ARG = "--round-build";
export class BuildCustodyError extends Error {}
export const buildPendingMessage = "build container custody is unresolved; reconcile the pending round on its original Docker host before continuing";

export function syncDirectory(/** @type {string} */ path) {
  if (process.platform === "win32") return;
  const dir = openSync(path, "r");
  try { fsyncSync(dir); } catch (e) { if (!["EINVAL", "ENOTSUP"].includes(/** @type {NodeJS.ErrnoException} */ (e).code ?? "")) throw e; }
  finally { closeSync(dir); }
}

export function claimBuild(/** @type {string} */ pending) {
  const buildDir = dirname(pending);
  const resultsRoot = dirname(buildDir);
  mkdirSync(buildDir, { recursive: true });
  const token = `direct-build/v1 ${randomUUID()}\n`;
  let fd;
  try { fd = openSync(pending, "wx"); }
  catch (e) {
    if (/** @type {NodeJS.ErrnoException} */ (e).code === "EEXIST") throw new BuildCustodyError(buildPendingMessage);
    throw e;
  }
  try { writeFileSync(fd, token); fsyncSync(fd); } finally { closeSync(fd); }
  syncDirectory(buildDir);
  syncDirectory(resultsRoot);
  syncDirectory(dirname(resultsRoot));
  return token;
}

export function releaseBuild(/** @type {string} */ pending, /** @type {string} */ token) {
  if (readFileSync(pending, "utf8") !== token) throw new BuildCustodyError(buildPendingMessage);
  unlinkSync(pending);
  syncDirectory(dirname(pending));
}

export function buildInvocation() {
  const args = process.argv.slice(2);
  const journaled = args.at(-1) === JOURNALED_BUILD_ARG;
  const handedOff = journaled || args.at(-1) === ROUND_BUILD_ARG;
  if (handedOff) args.pop();
  return { args, journaled, handedOff };
}

// The lock is outside the tree a launch may clear. A known Linux reboot invalidates
// the live exclusion, not the direct-build marker or the managed progress journal.
function lockPath(/** @type {string} */ checkout) {
  let boot = "local";
  if (process.platform === "linux") {
    try { boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim(); }
    catch { throw new BuildCustodyError("could not read the Fullstack host boot ID"); }
    if (!new RegExp(`^${FULLSTACK_BOOT_ID}$`).test(boot)) throw new BuildCustodyError("invalid Fullstack host boot ID");
  }
  return buildCustodyPrefix(checkout) + boot;
}

export function takeBuildCustody(/** @type {string} */ checkout, reservation = checkout === STANDALONE_CHECKOUT ? launchLock() : undefined) {
  const lock = lockPath(checkout);
  try { mkdirSync(lock); }
  catch (e) {
    if (/** @type {NodeJS.ErrnoException} */ (e).code === "EEXIST") throw new BuildCustodyError(busy);
    throw e;
  }
  if (reservation !== undefined) {
    // The collector takes the launch reservation first and then checks our lock.
    // Check in the opposite order so it cannot have admitted before we start work.
    let owner;
    try { owner = readlinkSync(reservation); }
    catch (e) {
      if (/** @type {NodeJS.ErrnoException} */ (e).code !== "ENOENT") {
        rmdirSync(lock);
        throw new BuildCustodyError("could not confirm standalone collection custody");
      }
    }
    if (owner?.startsWith(COLLECTION_OWNER_PREFIX)) {
      rmdirSync(lock);
      throw new BuildCustodyError("standalone collection holds custody of this checkout");
    }
  }
  return lock;
}

const handoff = (/** @type {string} */ round, /** @type {string} */ app, /** @type {string} */ token) =>
  JSON.stringify([round, app, token]);
const grant = (/** @type {string} */ lock, /** @type {string} */ token) => join(lock, `build-${token}`);

export function offerBuild(/** @type {string} */ lock, /** @type {string} */ round, /** @type {string} */ app) {
  const token = randomUUID();
  writeFileSync(grant(lock, token), handoff(round, app, token), { flag: "wx", mode: 0o600 });
  return token;
}

export function acceptBuild(/** @type {string} */ checkout, /** @type {string} */ round, /** @type {string} */ app) {
  const lock = lockPath(checkout), token = process.env[ROUND_BUILD_TICKET];
  try {
    if (!token || !new RegExp(`^${FULLSTACK_BOOT_ID}$`).test(token)) throw new Error();
    const offered = grant(lock, token);
    const accepted = `${offered}.used`, record = handoff(round, app, token);
    if (readFileSync(offered, "utf8") !== record) throw new Error();
    // Consume this grant, not a slot the runner could have reused for its next child.
    renameSync(offered, accepted);
    return () => {
      try {
        if (readFileSync(accepted, "utf8") !== record) throw new Error();
        renameSync(accepted, `${offered}.settled`);
      } catch {
        throw new BuildCustodyError("could not confirm the accepted Fullstack build handoff");
      }
    };
  } catch {
    throw new BuildCustodyError("build has no unused handoff from the owning Fullstack round");
  }
}

export function settleBuild(/** @type {string} */ lock, /** @type {string} */ token, /** @type {string} */ round, /** @type {string} */ app) {
  const offered = grant(lock, token);
  const settled = `${offered}.settled`;
  try {
    if (readFileSync(settled, "utf8") !== handoff(round, app, token) ||
        lstatSync(offered, { throwIfNoEntry: false }) || lstatSync(`${offered}.used`, { throwIfNoEntry: false })) throw new Error();
    unlinkSync(settled);
  } catch {
    throw new BuildCustodyError("build custody was not confirmed by the worker");
  }
}

/** Check only while holding checkout custody. Refuse redirected round directories. */
export function hasPendingBuild(/** @type {string} */ results) {
  const root = lstatSync(results, { throwIfNoEntry: false });
  if (!root) return false;
  return !root.isDirectory() || readdirSync(results, { withFileTypes: true }).some((entry) =>
    (entry.name.startsWith(REBUILD_PENDING_PREFIX) && entry.name.endsWith(REBUILD_PENDING_SUFFIX)) ||
    entry.isSymbolicLink() || (entry.isDirectory() &&
      !!lstatSync(join(results, entry.name, PENDING_DIRECT_BUILD), { throwIfNoEntry: false })));
}

/** Hold the same lock across observation and clear, with no release until the shell settles. */
export function withBuildCustody(/** @type {string} */ checkout, /** @type {string} */ script) {
  return `(
    IFS= read -r boot </proc/sys/kernel/random/boot_id && [[ "$boot" =~ ^${FULLSTACK_BOOT_ID}$ ]] ||
      { echo 'could not read the Fullstack host boot ID' >&2; exit 4; }
    lock=${quote(buildCustodyPrefix(checkout))}"$boot"
    mkdir -- "$lock" || { echo '${busy}' >&2; exit 4; }
    (${script})
    status=$?
    rmdir -- "$lock" || exit 4
    exit "$status"
  )`;
}

/** The first runner holds its own custody. Only start the second phase on success, under a new lock. */
export function standaloneBrowserCommand(/** @type {string} */ checkout, /** @type {string} */ round) {
  const second = withBuildCustody(checkout, [
    noPendingDirectBuild(posix.join(checkout, "bench/fullstack/results")),
    `cd ${quote(posix.join(checkout, "bench/browser"))} && node run-all.mjs ${quote(round)}`,
  ].join("\n"));
  return `{ command -v cargo >/dev/null || . "$HOME/.cargo/env"; } &&
    command -v cargo >/dev/null && node run-all.mjs ${quote(round)} 10 ${browserSuite.from} ${browserSuite.until} && ${second}`;
}
