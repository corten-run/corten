// Read a bounded inventory of standalone benchmark count journals. Installed outside /bench
// by the former launcher so a resumed checkout cannot substitute its old count reader.

/** run-all.mjs's steps in order; the slow builds come last. */
export const steps = ["cold-start", "fixture", "api", "count", "conform", "browser", "build"];

/**
 * Why a round that starts again may not go on past its count step, or null. A count step that
 * started and did not end may have left a `perf` or probe counting (countHalt), as when run-all.mjs
 * itself was killed in it: a reboot ends them, a start of run-all.mjs again in the same boot does
 * not, and the clean slate cannot tell the two apart. run-all.mjs writes the boot's ID
 * (/proc/sys/kernel/random/boot_id) on the step's start line, "<time> start count <boot ID>", so
 * the round goes on only where that step started in another boot, known by its ID.
 * @param {string} progress the progress file as resumeAt reads it
 * @param {string | null} bootId this boot's ID, or null where it cannot be read
 */
export function countRestartError(progress, bootId) {
  // A last line with no end is a write cut short (appendLine), which may have been the count
  // step's start: what it was is not known, so it is read as a count step that did not end.
  if (progress.length && !progress.endsWith("\n")) return "the round's progress file ends in a line cut short, so whether its count step started is not known and a perf or probe that step started may still run; nothing more runs on this host";
  /** @type {string | null} */
  let running = null;
  /** @type {string | undefined} */
  let started;
  for (const line of progress.split("\n")) {
    const [, what, step, boot] = line.trim().split(" ");
    if (what === "start" && steps.includes(step)) { running = step; started = boot; }
    else if (what === "end" && steps.includes(step)) running = null;
  }
  if (running !== "count") return null;
  const why = !started || !BOOT_ID.test(started) ? "its count step's start recorded no boot ID"
    : !bootId || !BOOT_ID.test(bootId) ? "this boot's ID cannot be read"
    : started === bootId ? "it started again in the boot its count step started in" : null;
  return why && `the round stopped in its count step and ${why}, so a perf or probe that step started may still run; nothing more runs on this host`;
}
const BOOT_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** @param {string} progress */
export function unfinishedBuildStart(progress) {
  /** @type {string | undefined | null} */
  let started = null;
  for (const line of progress.split("\n")) {
    const [, what, step, boot] = line.trim().split(" ");
    if (step !== "build") continue;
    if (what === "start") started = boot;
    if (what === "end") started = null;
  }
  return started;
}

/** The unattended child must be the app the current boot's build journal just recorded.
 * @param {string} progress
 * @param {string | null} boot
 * @param {string} app
 */
export function journalOwnsBuild(progress, boot, app) {
  if (!boot || !BOOT_ID.test(boot) || !progress.endsWith("\n") || unfinishedBuildStart(progress) !== boot) return false;
  const [, what, recorded, ...extra] = progress.slice(0, -1).split("\n").at(-1)?.split(" ") ?? [];
  return what === "build" && recorded === app && extra.length === 0;
}

/**
 * An unfinished build may have left daemon-side containers. The start is written and synced
 * before the first app; only its end or a known different boot permits automatic reset.
 * The caller checks countRestartError first, including the torn progress-line check.
 * @param {string} progress
 * @param {string | null} bootId
 */
export function buildRestartError(progress, bootId) {
  const started = unfinishedBuildStart(progress);
  if (started === null) return null;
  const why = !started || !BOOT_ID.test(started) ? "its build step's start recorded no boot ID"
    : !bootId || !BOOT_ID.test(bootId) ? "this boot's ID cannot be read"
    : started === bootId ? "it started again in the boot its build step started in" : null;
  return why && `the round stopped in its build step and ${why}, so Docker build containers may still run; nothing more runs on this host`;
}

// Bound what the controller and start guard read. The final clear compares a digest.
export const journalBudget = 32_768;
export const journalName = "results-[A-Za-z0-9._-]+\\.progress";

/** @param {string} output */
export function readCountProgress(output) {
  const normalized = output.replaceAll("\r\n", "\n");
  if (normalized.length > journalBudget + 100 || !normalized.endsWith("\nend progress\n")) return null;
  const [boot, version, ...rows] = normalized.slice(0, -"end progress\n".length).split("\n");
  if (!BOOT_ID.test(boot) || version !== "progress-v1" || rows.pop() !== "") return null;
  /** @type {Map<string, string>} */
  const journals = new Map();
  const row = new RegExp(`^(${journalName}) ([A-Za-z0-9+/]*={0,2})$`);
  let last = "";
  for (const line of rows) {
    const match = row.exec(line);
    if (!match || match[1] <= last) return null;
    const bytes = Buffer.from(match[2], "base64"), contents = bytes.toString("utf8");
    if (bytes.toString("base64") !== match[2] || !Buffer.from(contents).equals(bytes)) return null;
    last = match[1];
    journals.set(last, contents);
  }
  return { boot, journals };
}

/**
 * Keep the installed start guard's entry point and progress-v1 payload stable.
 * @param {ReturnType<typeof readCountProgress>} snapshot
 * @param {string} [except]
 */
export function hostCountError(snapshot, except) {
  if (!snapshot) return "the droplet's boot ID and progress journals could not be read, so whether a perf or probe may still run is not known";
  for (const [file, text] of snapshot.journals) {
    if (file === except) continue;
    const why = countRestartError(text, snapshot.boot);
    if (why) return `${file}: ${why}`;
  }
  for (const [file, text] of snapshot.journals) {
    if (file === except) continue;
    const why = buildRestartError(text, snapshot.boot);
    if (why) return `${file}: ${why}`;
  }
  return null;
}
