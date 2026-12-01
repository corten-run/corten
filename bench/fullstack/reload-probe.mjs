import { closeSync, mkdirSync, openSync, readFileSync, renameSync, rmdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { performance } from "node:perf_hooks";

/** Stage in a hidden directory that the dev watcher skips, on the same filesystem. */
export function replaceProbeSource(/** @type {string} */ stageDir, /** @type {string} */ file, /** @type {Buffer} */ expected,
    /** @type {Buffer} */ next, write = writeFileSync) {
  const check = () => {
    if (!readFileSync(file).equals(expected)) {
      throw new Error("The source changed outside this probe; leaving it alone");
    }
  };
  check();
  const staged = join(stageDir, "next");
  const fd = openSync(staged, "wx", statSync(file).mode & 0o777);
  let published = false;
  try {
    try {
      write(fd, next);
    } finally {
      closeSync(fd);
    }
    check();
    renameSync(staged, file);
    published = true;
  } finally {
    if (!published) rmSync(staged, { force: true });
  }
}

/**
 * Only one probe may own a checkout. This does not lock out unrelated editors.
 * @template T
 * @param {string} dir
 * @param {() => Promise<T>} run
 */
export async function withProbeLock(dir, run) {
  mkdirSync(dir);
  try {
    return await run();
  } finally {
    rmdirSync(dir);
  }
}

async function waitVisible(/** @type {import('@playwright/test').Locator} */ subject, /** @type {number} */ timeoutMs,
    /** @type {string} */ message) {
  let timer;
  const deadline = new Promise((_, reject) => {
    timer = setTimeout(() => reject(Object.assign(new Error(message), { name: "TimeoutError" })), timeoutMs);
  });
  try {
    await Promise.race([subject.waitFor({ state: "visible", timeout: timeoutMs }), deadline]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * If the dev stream times out first, no pending browser check may start a write.
 * Settle both waiters before returning to the driver's source restoration.
 * @param {Promise<unknown>} ready
 * @param {(save: () => void) => Promise<number>} observe
 * @param {() => void} save
 */
export async function saveAndWaitForReady(ready, observe, save) {
  let failed = false, failure;
  const readiness = ready.catch((error) => {
    failed = true;
    failure = error;
    throw error;
  });
  const seen = Promise.resolve().then(() => observe(() => {
    if (failed) throw failure;
    save();
  }));
  const [result, stream] = await Promise.allSettled([seen, readiness]);
  if (result.status === "rejected") throw result.reason;
  if (stream.status === "rejected") throw stream.reason;
  return result.value;
}

/**
 * Observe a warm dev server's edit in the tab that was already open. This is a host-clock
 * observation, including the write and Playwright's visibility polling, not a paint timestamp.
 * The caller owns a disposable source tree and supplies a synchronous save of a unique heading.
 * @param {import('@playwright/test').Page} page
 * @param {{before: string, after: string, save: () => void, timeoutMs: number}} edit
 * @param {() => number} now
 */
export async function observeSave(page, { before, after, save, timeoutMs }, now = () => performance.now()) {
  if (!before || !after || before === after || !Number.isFinite(timeoutMs) || timeoutMs <= 0) {
    throw new Error("Save observation needs two distinct headings and a positive timeout");
  }
  const oldHeading = page.getByRole("heading", { name: before, exact: true });
  const newHeading = page.getByRole("heading", { name: after, exact: true });
  const visible = page.locator(":visible");
  const documentWith = (present, absent) => page.locator("html").filter({ has: present.and(visible), hasNot: absent });
  await waitVisible(documentWith(oldHeading, newHeading), timeoutMs, "Expected only the original visible heading before the save");
  const url = page.url();

  const start = now();
  save();
  const remaining = timeoutMs - (now() - start);
  if (remaining <= 0) throw new Error("Save observation deadline expired during the write");
  await waitVisible(documentWith(newHeading, oldHeading), remaining, "The edit did not replace the heading before the deadline");
  const elapsedMs = now() - start;
  if (elapsedMs >= timeoutMs) throw new Error("Save observation deadline expired before visibility was recorded");
  if (page.url() !== url) {
    throw new Error("The edit did not replace the heading on the original page");
  }
  return elapsedMs;
}
