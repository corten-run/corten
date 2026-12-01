import { randomUUID } from "node:crypto";
import { closeSync, mkdirSync, openSync, readFileSync, renameSync, rmdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { performance } from "node:perf_hooks";

/** @param {string} heading */
export function probeHeadings(heading) {
  const marker = randomUUID();
  return (/** @type {number} */ run) => `${heading} reload sample ${run} ${marker}`;
}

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

/** @template T @param {() => Promise<T>} run @param {number} timeoutMs @param {string} message */
async function bounded(run, timeoutMs, message) {
  let timer;
  const deadline = new Promise((_, reject) => {
    timer = setTimeout(() => reject(Object.assign(new Error(message), { name: "TimeoutError" })), timeoutMs);
  });
  try {
    return await Promise.race([run(), deadline]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * @template T
 * @param {import('@playwright/test').Browser} browser
 * @param {number} timeoutMs
 * @param {(page: import('@playwright/test').Page) => Promise<T>} run
 */
export async function withProbePage(browser, timeoutMs, run) {
  try {
    return await run(await bounded(() => browser.newPage(), timeoutMs, "Opening the probe page timed out"));
  } finally {
    await bounded(() => browser.close(), timeoutMs, "Closing the probe browser timed out");
  }
}

/** @param {import('@playwright/test').Page} page @param {string} present @param {string} absent */
function documentWith(page, present, absent) {
  const heading = (/** @type {string} */ name) => page.getByRole("heading", { name, exact: true });
  return page.locator("html").filter({ has: heading(present).and(page.locator(":visible")), hasNot: heading(absent) });
}

/** @param {import('@playwright/test').Locator} subject @param {number} timeoutMs @param {string} message */
function waitVisible(subject, timeoutMs, message) {
  return bounded(() => subject.waitFor({ state: "visible", timeout: timeoutMs }), timeoutMs, message);
}

/** @param {import('@playwright/test').Page} page @param {string} url @param {number} timeoutMs */
export function watchDevStream(page, url, timeoutMs) {
  let generation = 0;
  const requests = new WeakMap();
  const subscribed = new Map();
  page.on("framenavigated", (frame) => { if (frame === page.mainFrame()) generation += 1; });
  page.on("request", (request) => {
    if (request.url() === url && request.resourceType() === "eventsource" && request.frame() === page.mainFrame()) {
      requests.set(request, generation);
    }
  });
  const responseGeneration = (/** @type {import('@playwright/test').Response} */ response) =>
    response.status() === 200 && /^text\/event-stream(?:\s*;|$)/i.test(response.headers()["content-type"] ?? "")
      ? requests.get(response.request()) : undefined;
  page.on("response", (response) => {
    const active = responseGeneration(response);
    if (active !== undefined) subscribed.set(response.request(), active);
  });
  const closed = (/** @type {import('@playwright/test').Request} */ request) => {
    requests.delete(request);
    subscribed.delete(request);
  };
  page.on("requestfinished", closed);
  page.on("requestfailed", closed);
  const isSubscribed = (/** @type {number} */ expected) => expected !== 0 && [...subscribed.values()].includes(expected);
  const requireCurrent = (/** @type {number} */ expected) => {
    if (generation !== expected) throw new Error("The document changed during the dev reload check");
  };
  async function ready(/** @type {number} */ expected, budget = timeoutMs) {
    requireCurrent(expected);
    if (!isSubscribed(expected)) {
      await bounded(() => page.waitForResponse((response) => responseGeneration(response) === expected,
        { timeout: budget }), budget, "The replacement document did not subscribe to dev reloads");
    }
    requireCurrent(expected);
    if (!isSubscribed(expected)) throw new Error("The dev event stream closed before the document was ready");
  }
  return {
    beforeSave() {
      if (!isSubscribed(generation)) throw new Error("The current document has no open dev event stream");
      return generation;
    },
    async readyInitial(/** @type {string} */ present, /** @type {string} */ absent) {
      const deadline = performance.now() + timeoutMs;
      const remaining = () => {
        const ms = Math.ceil(deadline - performance.now());
        if (ms <= 0) throw new Error("Dev document readiness deadline expired");
        return ms;
      };
      const document = documentWith(page, present, absent);
      // The preceding invocation may still be rebuilding the original source on startup.
      await waitVisible(document, remaining(), "The expected heading did not become visible for dev readiness");
      const expected = generation;
      if (!expected) throw new Error("The probe did not observe the initial document load");
      await ready(expected, remaining());
      await waitVisible(document, remaining(), "The subscribed document did not show the expected heading");
      remaining();
      requireCurrent(expected);
    },
    async visibleAfter(/** @type {number} */ previous, /** @type {import('@playwright/test').Locator} */ document,
        /** @type {number} */ budget) {
      const deadline = performance.now() + budget;
      if (generation <= previous) {
        await bounded(() => page.waitForEvent("framenavigated", {
          predicate: (frame) => frame === page.mainFrame() && generation > previous, timeout: budget,
        }), budget, "The save did not replace the dev document");
      }
      const expected = generation;
      const remaining = Math.ceil(deadline - performance.now());
      if (remaining <= 0) throw new Error("The replacement document missed the visibility deadline");
      await waitVisible(document, remaining, "The edit did not replace the heading before the deadline");
      requireCurrent(expected);
      return expected;
    },
    ready,
  };
}

/**
 * Observe a warm dev server's edit in the tab that was already open. This is a host-clock
 * observation, including the write and Playwright's visibility polling, not a paint timestamp.
 * The caller owns a disposable source tree and supplies a synchronous save of a unique heading.
 * @param {import('@playwright/test').Page} page
 * @param {{before: string, after: string, save: () => void, timeoutMs: number, stream?: ReturnType<typeof watchDevStream>}} edit
 * @param {() => number} now
 */
export async function observeSave(page, { before, after, save, timeoutMs, stream }, now = () => performance.now()) {
  if (!before || !after || before === after || !Number.isFinite(timeoutMs) || timeoutMs <= 0) {
    throw new Error("Save observation needs two distinct headings and a positive timeout");
  }
  await waitVisible(documentWith(page, before, after), timeoutMs, "Expected only the original visible heading before the save");
  const url = page.url();
  const previous = stream?.beforeSave() ?? 0;

  const start = now();
  save();
  const remaining = timeoutMs - (now() - start);
  if (remaining <= 0) throw new Error("Save observation deadline expired during the write");
  const document = documentWith(page, after, before);
  let changed = 0;
  if (stream) changed = await stream.visibleAfter(previous, document, remaining);
  else await waitVisible(document, remaining, "The edit did not replace the heading before the deadline");
  const elapsedMs = now() - start;
  if (elapsedMs >= timeoutMs) throw new Error("Save observation deadline expired before visibility was recorded");
  if (page.url() !== url) {
    throw new Error("The edit did not replace the heading on the original page");
  }
  // Readiness is outside the measured interval, but must belong to the same document.
  if (stream) await stream.ready(changed);
  return elapsedMs;
}
