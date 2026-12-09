import { randomUUID } from "node:crypto";
import { execFileSync } from "node:child_process";
import { closeSync, fstatSync, lstatSync, mkdirSync, openSync, readFileSync, realpathSync, renameSync, rmdirSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { performance } from "node:perf_hooks";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";

/** @param {string} root @param {NodeJS.ProcessEnv} [env] */
export function linkedProbeGit(root, env = process.env) {
  const clean = fixtureGitEnv({}, env);
  if (Object.keys(clean).length !== Object.keys(env).length) {
    throw new Error("Remove inherited Git repository selectors before running the source probe");
  }
  /** @param {string[]} argv @param {Buffer} [input] @param {string} [isolatedIndex] */
  const git = (argv, input, isolatedIndex) => execFileSync("git", ["--no-replace-objects", ...argv], {
    cwd: root, env: isolatedIndex ? { ...clean, GIT_INDEX_FILE: isolatedIndex } : clean,
    encoding: "utf8", maxBuffer: 8 * 1024 * 1024, timeout: isolatedIndex ? 30_000 : 5000, input,
  }).trim();
  if (realpathSync(git(["rev-parse", "--show-toplevel"])) !== realpathSync(root) ||
      git(["rev-parse", "--path-format=absolute", "--git-dir"]) === git(["rev-parse", "--path-format=absolute", "--git-common-dir"])) {
    throw new Error("Use a dedicated linked worktree for the temporary source edit");
  }
  return git;
}

export const watchlistSource = "examples/watchlist/src/home.rs";

/** @param {string} root @param {string} [path] */
export function probeSourcePath(root, path = watchlistSource) {
  if (path !== ".node-version" && !path.split("/").every((part) => /^[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)*$/.test(part))) {
    throw new Error("Use a repository-relative probe input path");
  }
  const file = join(realpathSync(root), path);
  const dir = dirname(file);
  if (realpathSync(dir) !== dir || !lstatSync(file).isFile()) {
    throw new Error("The probe input must be a regular file in the linked checkout, without redirected directories");
  }
  return file;
}

/** @param {string} heading */
export function probeHeadings(heading) {
  const marker = randomUUID();
  return (/** @type {number} */ run) => `${heading} reload sample ${run} ${marker}`;
}

/** @typedef {{dir: string, check: () => void}} ProbeLock */

/** Stage in a hidden directory that the dev watcher skips, on the same filesystem. */
export function replaceProbeSource(/** @type {ProbeLock} */ lock, /** @type {string} */ file, /** @type {Buffer} */ expected,
    /** @type {Buffer} */ next, write = writeFileSync) {
  const check = () => {
    if (!readFileSync(file).equals(expected)) {
      throw new Error("The source changed outside this probe; leaving it alone");
    }
  };
  lock.check();
  check();
  const staged = join(lock.dir, "next"), mode = statSync(file).mode & 0o777;
  lock.check();
  const fd = openSync(staged, "wx", mode);
  /** @type {import('node:fs').BigIntStats | undefined} */
  let owned;
  const checkStage = () => {
    lock.check();
    const current = lstatSync(staged, { bigint: true });
    if (!owned || !current.isFile() || current.dev !== owned.dev || current.ino !== owned.ino) {
      throw new Error("The staged source was replaced; leaving it alone");
    }
  };
  try {
    let failure;
    try {
      owned = fstatSync(fd, { bigint: true });
      checkStage();
      write(fd, next);
    } catch (error) {
      failure = { error };
      throw error;
    } finally {
      try {
        closeSync(fd);
      } catch (error) {
        if (failure) throw new AggregateError([failure.error, error], "The probe also failed while closing its staged source", { cause: failure.error });
        throw error;
      }
    }
    check();
    checkStage();
    renameSync(staged, file);
  } catch (error) {
    // A failed ownership check never licenses removing the pathname.
    try { checkStage(); } catch { throw error; }
    try { unlinkSync(staged); } catch (cleanup) {
      throw new AggregateError([error, cleanup], "The probe also failed while removing its staged source", { cause: error });
    }
    throw error;
  }
}

/**
 * Only one probe may own a checkout. This does not lock out unrelated editors.
 * @template T
 * @param {string} dir
 * @param {(lock: ProbeLock) => Promise<T>} run
 */
export async function withProbeLock(dir, run) {
  const parent = realpathSync(dirname(dir));
  mkdirSync(dir);
  const owned = lstatSync(dir, { bigint: true });
  const check = () => {
    if (realpathSync(dirname(dir)) !== parent) throw new Error("The source lock directory was redirected; leaving it alone");
    const current = lstatSync(dir, { bigint: true });
    if (!current.isDirectory() || current.dev !== owned.dev || current.ino !== owned.ino) {
      throw new Error("The source lock was replaced; leaving it alone");
    }
  };
  return withProbeCleanup(() => run({ dir, check }), () => {
    check();
    rmdirSync(dir);
  }, "releasing the source lock");
}

/** @template T @param {() => Promise<T>} run @param {() => void | Promise<void>} cleanup @param {string} action */
export async function withProbeCleanup(run, cleanup, action) {
  let failure;
  try {
    return await run();
  } catch (error) {
    failure = { error };
    throw error;
  } finally {
    try {
      await cleanup();
    } catch (error) {
      if (failure) throw new AggregateError([failure.error, error], `The probe also failed while ${action}`, { cause: failure.error });
      throw error;
    }
  }
}

/** @template T @param {() => Promise<T>} run @param {number} timeoutMs @param {string} message */
export async function bounded(run, timeoutMs, message) {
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
  return withProbeBrowser(browser, timeoutMs, (open) => open().then(run));
}

/**
 * @template T
 * @param {import('@playwright/test').Browser} browser
 * @param {number} timeoutMs
 * @param {(open: (options?: Parameters<typeof browser.newPage>[0]) => Promise<import('@playwright/test').Page>) => Promise<T>} run
 */
export async function withProbeBrowser(browser, timeoutMs, run) {
  return withProbeCleanup(
    () => run((options) => bounded(() => browser.newPage(options), timeoutMs, "Opening the probe page timed out")),
    () => bounded(() => browser.close(), timeoutMs, "Closing the probe browser timed out"),
    "closing the browser",
  );
}

/** @param {import('@playwright/test').Page} page @param {string} present @param {string} absent
 * @param {string} [headingSelector] */
function documentWith(page, present, absent, headingSelector) {
  const heading = (/** @type {string} */ name) => {
    const named = page.getByRole("heading", { name, exact: true });
    return headingSelector ? named.and(page.locator(headingSelector)) : named;
  };
  return page.locator("html").filter({ has: heading(present).and(page.locator(":visible")), hasNot: heading(absent) });
}

/** @param {import('@playwright/test').Locator} subject @param {number} timeoutMs @param {string} message */
function waitVisible(subject, timeoutMs, message) {
  return bounded(() => subject.waitFor({ state: "visible", timeout: timeoutMs }), timeoutMs, message);
}

/** @param {import('@playwright/test').Page} page @param {string} url @param {number} timeoutMs */
export async function watchDevStream(page, url, timeoutMs) {
  const session = await bounded(() => page.context().newCDPSession(page), timeoutMs, "Opening the Chromium probe session timed out");
  let loader = "", frameId = "";
  const open = new Set();
  /** @type {Set<() => void>} */
  const watchers = new Set();
  const notify = () => { for (const watcher of watchers) watcher(); };
  // CDP reports same-document history changes separately, without a new document loader.
  session.on("Page.frameNavigated", ({ frame }) => {
    if (frame.parentId || (frame.id === frameId && frame.loaderId === loader)) return;
    frameId = frame.id;
    loader = frame.loaderId;
    open.clear();
    notify();
  });
  session.on("Network.responseReceived", (event) => {
    const { response } = event;
    if (!loader || event.frameId !== frameId || event.loaderId !== loader || event.type !== "EventSource" ||
        response.url !== url || response.status !== 200) return;
    if (response.mimeType !== "text/event-stream") return;
    open.add(event.requestId);
    notify();
  });
  const closed = (/** @type {{requestId: string}} */ event) => { if (open.delete(event.requestId)) notify(); };
  session.on("Network.loadingFinished", closed);
  session.on("Network.loadingFailed", closed);
  await bounded(() => Promise.all([session.send("Page.enable"), session.send("Network.enable")]),
    timeoutMs, "Enabling Chromium's document and event-stream observers timed out");

  /** @param {() => boolean} predicate @param {number} budget @param {string} message */
  async function waitFor(predicate, budget, message) {
    if (predicate()) return;
    /** @type {() => void} */
    let watcher;
    try {
      await bounded(() => new Promise((resolve) => {
        watcher = () => { if (predicate()) resolve(undefined); };
        watchers.add(watcher);
      }), budget, message);
    } finally {
      watchers.delete(watcher);
    }
  }
  const requireCurrent = (/** @type {string} */ expected) => {
    if (loader !== expected) throw new Error("The document changed during the dev reload check");
  };
  async function ready(/** @type {string} */ expected, budget = timeoutMs) {
    requireCurrent(expected);
    await waitFor(() => loader !== expected || open.size > 0, budget, "The replacement document did not subscribe to dev reloads");
    requireCurrent(expected);
    if (!open.size) throw new Error("The dev event stream closed before the document was ready");
  }
  return {
    beforeSave() {
      if (!open.size) throw new Error("The current document has no open dev event stream");
      return loader;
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
      const expected = loader;
      if (!expected) throw new Error("The probe did not observe the initial document load");
      await ready(expected, remaining());
      await waitVisible(document, remaining(), "The subscribed document did not show the expected heading");
      remaining();
      requireCurrent(expected);
    },
    async visibleAfter(/** @type {string} */ previous, /** @type {import('@playwright/test').Locator} */ document,
        /** @type {number} */ budget, observe = waitVisible) {
      const deadline = performance.now() + budget;
      await waitFor(() => !!loader && loader !== previous, budget, "The save did not replace the dev document");
      const expected = loader;
      if (!expected || expected === previous) throw new Error("The save did not replace the dev document");
      const remaining = Math.ceil(deadline - performance.now());
      if (remaining <= 0) throw new Error("The replacement document missed the visibility deadline");
      await observe(document, remaining, "The edit did not replace the heading before the deadline");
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
 * @param {{headingSelector?: string,
 *   preflight?: (...args: Parameters<typeof waitVisible>) => Promise<void | (() => void)>,
 *   observe?: typeof waitVisible, confirm?: () => Promise<void>}} hooks
 */
export async function observeSave(page, { before, after, save, timeoutMs, stream }, now = () => performance.now(),
    { headingSelector, preflight = waitVisible, observe = waitVisible, confirm } = {}) {
  if (!before || !after || before === after || !Number.isFinite(timeoutMs) || timeoutMs <= 0) {
    throw new Error("Save observation needs two distinct headings and a positive timeout");
  }
  const requireOriginal = await preflight(documentWith(page, before, after, headingSelector), timeoutMs,
    "Expected only the original visible heading before the save");
  requireOriginal?.();
  const url = page.url();
  const previous = stream?.beforeSave() ?? "";

  const start = now();
  save();
  const remaining = timeoutMs - (now() - start);
  if (remaining <= 0) throw new Error("Save observation deadline expired during the write");
  const document = documentWith(page, after, before, headingSelector);
  let changed = "";
  if (stream) changed = await stream.visibleAfter(previous, document, remaining, observe);
  else await observe(document, remaining, "The edit did not replace the heading before the deadline");
  const elapsedMs = now() - start;
  if (elapsedMs >= timeoutMs) throw new Error("Save observation deadline expired before visibility was recorded");
  if (page.url() !== url) {
    throw new Error("The edit did not replace the heading on the original page");
  }
  // Check both paired apps at the same point, before any app-specific readiness wait.
  if (confirm) await confirm();
  // Readiness is outside the measured interval, but must belong to the same document.
  if (stream) await stream.ready(changed);
  return elapsedMs;
}
