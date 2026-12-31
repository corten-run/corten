import { AsyncLocalStorage } from "node:async_hooks";
import { chromium, firefox, webkit } from "@playwright/test";
import { browserBug } from "../lib/browser-bugs.mjs";
import { steady } from "../lib/steady.mjs";
import { DriverTimeout, driverStep, guardedStep, within, withCleanup } from "./deadline.mjs";
import { stall } from "../lib/stall.mjs";
import { validateServer, httpChecks } from "./http.mjs";

const base = process.argv[2] ?? "http://localhost:18480";
const engines = { chromium, firefox, webkit };
/**
 * The runtime swaps this request's answer into the page (`corten: nav` or `action`); the page it
 * fetches whole after a write asks with `corten: page` and is drawn as a full load's.
 * @param {import("@playwright/test").Request} r
 */
const swapped = (r) => ["nav", "action"].includes(r.headers()["corten"] ?? "");
/**
 * Names of form controls that shadow a member the runtime reads or calls on a form (a control's
 * `name` becomes the form's property): the shadowed-form checks put a control of each in a form,
 * and reach that form's own members through the prototype themselves.
 */
const shadowing = [
  "hasAttribute",
  "getAttribute",
  "closest",
  "matches",
  "querySelector",
  "querySelectorAll",
  "getElementsByTagName",
  "isConnected",
  "contains",
  "remove",
  "append",
  "replaceWith",
  "replaceChildren",
  "children",
  "attributes",
  "focus",
  "style",
  "setAttribute",
  "removeAttribute",
  "toggleAttribute",
  "addEventListener",
  "removeEventListener",
  "reset",
  "parentElement",
  "parentNode",
  "nextSibling",
  "firstChild",
  "firstElementChild",
  "nextElementSibling",
  "localName",
  "nodeName",
  "childNodes",
  "childElementCount",
  "outerHTML",
  "textContent",
  "cloneNode",
  "ownerDocument",
  "tagName",
  "insertBefore",
  "showPopover",
  "scrollWidth",
  "clientWidth",
  "clientLeft",
  "getBoundingClientRect",
  "getClientRects",
  "scrollBy",
  "scrollIntoView",
];
const names = process.argv.slice(3).length ? process.argv.slice(3) : Object.keys(engines);

// A helper called by a case can itself check or skip. Buffer those calls in
// the owning async operation, not a process-wide queue shared by other cases.
const reports = new AsyncLocalStorage();
const failures = [];
let engine = "";
const skipped = [];
const seen = stall(5, () => `[${engine}] still loading:\n${pending().join("\n") || "  nothing"}`);
/** A check this browser cannot make, and why. */
const skip = (/** @type {string} */ name, /** @type {string} */ why) => {
  if (reports.getStore()) return reports.getStore().skip(name, why);
  seen(`[${engine}] ${name}`);
  console.log(`skip [${engine}] ${name} (${why})`);
  skipped.push(`[${engine}] ${name}`);
};
const check = (name, ok, detail = "") => {
  if (reports.getStore()) return reports.getStore().check(name, ok, detail);
  seen(`[${engine}] ${name}`);
  console.log(`${ok ? "ok  " : "FAIL"} [${engine}] ${name}${detail ? ` (${detail})` : ""}`);
  if (!ok) failures.push(`[${engine}] ${name}`);
};
/**
 * Watches the element at `selector` for its busy mark: whether it was marked while `<main>` was,
 * and what the page showed when the mark went (read by `busyEnded`). Observed on the element
 * itself, so a mark cleared after a swap removed it is seen too.
 * @param {import("@playwright/test").Page} page @param {string} selector
 */
const watchBusy = (page, selector) =>
  driverStep("watchBusy: install busy observer", page.evaluate((selector) => {
    const el = /** @type {Element} */ (document.querySelector(selector));
    /** @type {{ with: boolean, then: { path: string, stories: number } | null }} */
    const seen = { with: false, then: null };
    /** @type {any} */ (window).__busy = seen;
    new MutationObserver((_, observer) => {
      if (el.getAttribute("aria-busy") === "true") {
        seen.with ||= !!document.querySelector("main[aria-busy]");
        return;
      }
      seen.then = { path: location.pathname, stories: document.querySelectorAll("#stories > li").length };
      observer.disconnect();
    }).observe(el, { attributes: true, attributeFilter: ["aria-busy"] });
  }, selector));
/** @param {string} message */
export const expectedBadGateway = (message) =>
  message === "Failed to load resource: the server responded with a status of 502 (Bad Gateway)";

/** Some requests may already have been cancelled. Handle a browser refusal,
 * not a missed driver deadline. Keep the guarded promise intact until named.
 * @param {string} name @param {Promise<void>} work @param {(error: Error) => void} [refused] */
export function settleReply(name, work, refused) {
  return driverStep(name, work).catch((error) => {
    if (error instanceof DriverTimeout) throw error;
    refused?.(error);
  });
}

/** @param {string} name @param {import("@playwright/test").Route} route
 * @param {Parameters<import("@playwright/test").Route["fulfill"]>[0]} options */
export const deliverFixture = (name, route, options) => settleReply(name, route.fulfill(options), (cause) => {
  throw new Error(`${name} failed`, { cause });
});

/**
 * A shared page stays open and keeps its other routes. Targeted unroute stops new dispatch but
 * does not wait for callbacks already sent to this handler; observe their errors after draining.
 * @param {import("@playwright/test").Page} page @param {string} name
 * @param {Parameters<import("@playwright/test").Page["route"]>[0]} match
 * @param {(route: import("@playwright/test").Route) => Promise<void>} respond
 */
export function watchRoute(page, name, match, respond) {
  /** @type {Set<Promise<void>>} */
  const active = new Set();
  /** @type {{ error: unknown } | undefined} */
  let failure;
  const failed = Promise.withResolvers();
  /** @param {import("@playwright/test").Route} route */
  const handler = (route) => {
    const reply = Promise.resolve().then(() => respond(route)).catch(async (error) => {
      failure ??= { error };
      failed.resolve(error);
      try {
        await driverStep(`${name}: abort the failed response`, route.abort());
      } catch {
        // The request may already be gone. Keep the original response error.
      }
    }).finally(() => active.delete(reply));
    active.add(reply);
    return reply;
  };
  return {
    // A failed reply can leave a navigation waiting even after an abort.
    /** @template T @param {Promise<T>} work */
    during: (work) => Promise.race([work, failed.promise.then((error) => { throw error; })]),
    install: () => driverStep(`${name}: install route`, page.route(match, handler)),
    remove: async () => {
      /** @type {unknown[]} */
      const errors = [];
      try {
        await driverStep(`${name}: remove route`, page.unroute(match, handler));
      } catch (error) {
        errors.push(error);
      }
      try {
        await driverStep(`${name}: drain route callbacks`, Promise.all(active), 10_000);
      } catch (error) {
        errors.push(error);
      }
      // Check even if the drain timed out on a different callback.
      // A handler may tolerate a cancelled request, but never the guard's own deadline.
      const pageFailure = guarded.get(page)?.failure;
      if (failure) errors.unshift(failure.error);
      if (pageFailure && !errors.includes(pageFailure)) errors.push(pageFailure);
      if (errors.length) {
        for (const secondary of errors.slice(1)) console.error("smoke cleanup:", secondary);
        throw errors[0];
      }
    },
  };
}

/** Keep a shared page's routes local to one case, including partial setup.
 * Unblock held replies before waiting for any handler to return.
 * @template T @param {import("@playwright/test").Page} page @param {string} name
 * @param {(routes: {install: (match: Parameters<typeof watchRoute>[2], respond: Parameters<typeof watchRoute>[3]) => Promise<void>}) => Promise<T>} run
 * @param {...(() => unknown)} release */
export function withRoutes(page, name, run, ...release) {
  /** @type {Array<() => Promise<void>>} */
  const remove = [];
  return afterCleanup(() => withCleanup(() => run({
    install(match, respond) {
      const fixture = watchRoute(page, typeof match === "string" ? `${name}: ${match}` : name, match, respond);
      remove.unshift(fixture.remove);
      return fixture.install();
    },
  }), () => cleanUp(...release, ...remove)));
}

/** Hold observations until their required cleanup has settled. A recorded body failure and
 * the teardown error can both matter; report both and still stop on unconfirmed cleanup.
 * @template T @param {(record: typeof check, deferSkip: typeof skip) => Promise<T>} run @param {typeof check} [report] */
export async function reportChecksAfter(run, report = check) {
  /** @type {Array<(failure?: string) => void>} */
  const recorded = [];
  let result;
  try {
    result = await run(
      (name, ok, detail) => recorded.push((failure) => failure === undefined
        ? report(name, ok, detail)
        : report(name, false, `${detail ? `${detail}; ` : ""}${failure}`)),
      (...args) => recorded.push((failure) => { if (failure === undefined) skip(...args); }),
    );
  } catch (error) {
    const message = (error instanceof Error ? error.message : String(error)).split("\n")[0];
    for (const report of recorded) report(message);
    throw error;
  }
  for (const report of recorded) report();
  return result;
}

/** Defer nested helpers' checks as well as those made directly by the owner.
 * @template T @param {() => Promise<T>} run */
function afterCleanup(run) {
  return reportChecksAfter((check, skip) => reports.run({ check, skip }, run));
}

/** @param {import("@playwright/test").BrowserContext} context @param {string} name @param {number} [ms] */
function closeContext(context, name, ms = 30_000) {
  return driverStep(`${name}: close context`, context.close(), ms);
}

/** @param {import("@playwright/test").BrowserContext} context @param {string} name */
export async function openPage(context, name) {
  return guardPage(await driverStep(`${name}: open page`, context.newPage(), 30_000), name, context);
}

/**
 * Sends a form without JavaScript: presses `button` and gives the answer to its post to `path`
 * once the document that post led to has loaded, directly or through redirects. The press, the
 * post and the load share 30 seconds, and a failure names the one that did not happen. Nothing is
 * pressed twice.
 * @param {import("@playwright/test").Page} page @param {string} name @param {string} button
 * @param {string} path
 */
export async function nativePost(page, name, button, path) {
  const budget = steps(30_000, "the native form exceeded 30 s");
  const target = new URL(path, base).href;
  let phase = "load the previous document";
  try {
    await budget.step(() => page.waitForLoadState("load"));
    // Arm before activating. The catch also handles page closure if the press fails.
    const loaded = page.waitForNavigation({ waitUntil: "load", timeout: 30_000 }).catch(() => null);
    // This page's own navigation, not an unrelated post seen while it loads.
    const sent = page.waitForRequest((r) => r.isNavigationRequest() && r.frame() === page.mainFrame() && r.method() === "POST" && r.url() === target,
      { timeout: 30_000 }).catch(() => null);
    phase = "activate submit";
    await budget.step(() => page.locator(button).press("Enter", { noWaitAfter: true, timeout: 30_000 }));
    phase = "observe the form POST";
    const request = await budget.step(() => sent);
    if (!request) throw new Error("no matching request");
    phase = "load the POST destination";
    const navigation = await budget.step(() => loaded);
    let origin = navigation?.request();
    while (origin?.redirectedFrom()) origin = origin.redirectedFrom();
    if (origin !== request) throw new Error("loaded navigation did not originate at the form POST");
    phase = "read the POST response";
    const response = await budget.step(() => request.response());
    if (!response) throw new Error("no POST response");
    return response;
  } catch (error) {
    throw new Error(name + ": " + phase + ": " + String(error).split("\n")[0] + "; the page is at " + page.url());
  }
}

// Keep the actual page (and thus request.frame().page() identity), as steady() does.
// Route callbacks run independently of the action that needs their reply. Time only
// driver work, never the intentional wait before a fixture releases a held request.
const guarded = new WeakMap();

/** A route may start late or still be waiting when an action throws. Release
 * even those holds before draining the owning page's in-flight callbacks.
 * @param {import("@playwright/test").Page} page */
export function holdReply(page) {
  const { promise, resolve } = Promise.withResolvers();
  const owner = guarded.get(page);
  const releases = owner.releases;
  const release = () => {
    releases.delete(release);
    resolve(undefined);
  };
  if (owner.closing) release();
  else releases.add(release);
  return { promise, release };
}

const contextDrains = new WeakMap();

/** @param {import("@playwright/test").Page} page @param {string} name */
function guardPage(page, name, context) {
  if (guarded.has(page)) return page;
  const pending = new Set();
  const replies = new Set();
  const sending = new Set();
  let closed;
  let failure;
  const fail = (error) => {
    failure ??= error;
    for (const reject of pending) reject(failure);
  };
  const releases = new Set();
  const owner = { releases, closing: false, get failure() { return failure; } };
  guarded.set(page, owner);
  contextDrains.get(context)?.push(async () => {
    owner.closing = true;
    for (const release of releases) release();
    // An outer step may have expired before the driver's own timer.
    for (const reject of pending) reject(new Error(`${name}: page is closing`));
    const drain = async () => {
      while (replies.size) await Promise.allSettled(replies);
    };
    try {
      try {
        await driverStep(`${name}: drain route callbacks`, drain(), 10_000);
      } catch (error) {
        if (!failure) throw error;
        console.error("smoke cleanup:", error);
      }
      if (failure) throw failure;
    } finally {
      // A callback can start another command while the drain is in progress.
      closed = new Error(`${name}: page is closed`);
      for (const reject of [...pending, ...sending]) reject(closed);
    }
  });
  const command = (method, args, work) => {
    // A single steady navigation can include a retry and WebKit gate cleanup
    // (90 s). The Chromium probe wraps two such calls in its own 160 s bound.
    const pairedFrame = method === "waitForEvent" && args[0] === "framenavigated" && args[1]?.timeout === 0;
    // Allow the browser its full observation window before declaring a driver stall.
    const options = method === "waitForFunction" ? args[2]
      : method === "waitForNavigation" || method === "reload" ? args[0]
      : method.startsWith("waitFor") || method === "goto" ? args[1] : undefined;
    const budget = options?.timeout ?? 0;
    const fallback = method === "route" || method === "unroute" ? 5000
      : method === "goto" || method === "reload" || pairedFrame ? 95_000 : 30_000;
    const ms = Math.max(fallback, budget + 1000);
    const { promise, reject } = Promise.withResolvers();
    pending.add(reject);
    // A handler that tolerates an expected browser rejection must not turn
    // our own deadline into a pass by sampling the page again.
    const result = guardedStep(ms, `${name}: ${method} timed out after ${ms} ms`, Promise.race([work, promise]), fail,
      () => pending.delete(reject));
    // A waiter can reject while its triggering action is still being awaited.
    void result.catch(() => {});
    return result;
  };
  for (const method of ["goto", "reload", "goBack", "goForward", "evaluate", "evaluateHandle", "$", "$$", "$eval", "$$eval",
    "waitForFunction", "waitForSelector", "waitForURL", "waitForLoadState", "waitForNavigation", "waitForTimeout",
    "waitForRequest", "waitForResponse", "waitForEvent", "click", "hover", "fill", "tap", "selectOption", "focus",
    "inputValue", "textContent", "getAttribute", "setContent", "setInputFiles", "dispatchEvent", "check", "title"]) {
    const call = page[method]?.bind(page);
    if (call) page[method] = (...args) => failure || closed ? Promise.reject(failure ?? closed) : command(method, args, call(...args));
  }

  for (const device of ["keyboard", "mouse"]) {
    for (const method of device === "keyboard" ? ["type", "press"] : ["move", "click"]) {
      const call = page[device]?.[method]?.bind(page[device]);
      if (call) page[device][method] = (...args) =>
        failure || closed ? Promise.reject(failure ?? closed) : command(`${device}.${method}`, args, call(...args));
    }
  }

  // Use the same wrapper for targeted unroute. A timed out reply still fails the
  // case if its handler normally ignores errors for requests the page abandoned.
  const handlers = new WeakMap();
  const install = page.route?.bind(page);
  const remove = page.unroute?.bind(page);
  if (install) page.route = (match, handler, ...options) => {
    if (!handlers.has(handler)) handlers.set(handler, (route, request) => {
      const label = typeof match === "string" ? match : "matched route";
      const bound = (target, method) => {
        const send = target[method]?.bind(target);
        if (!send) return;
        target[method] = (...args) => {
          const ms = method === "fetch" ? args[0]?.timeout || 5000 : 5000;
          const what = `${name}: ${method} ${label} timed out after ${ms} ms`;
          if (closed) return Promise.reject(closed);
          const work = send(...args);
          const { promise, reject } = Promise.withResolvers();
          sending.add(reject);
          const reply = guardedStep(ms, what, Promise.race([work, promise]), fail, () => {
            replies.delete(reply);
            sending.delete(reject);
          });
          replies.add(reply);
          return reply;
        };
      };
      for (const method of ["fulfill", "continue", "fallback", "abort", "fetch"]) bound(route, method);
      // The callback may be waiting on a hold or reading a response body
      // between two driver operations. Track that interval as well.
      const callback = Promise.resolve().then(() => handler(route, request))
        .catch(fail).finally(() => replies.delete(callback));
      replies.add(callback);
      return callback;
    });
    return command("route", [], install(match, handlers.get(handler), ...options));
  };
  if (remove) page.unroute = (match, handler) => command("unroute", [], remove(match, handlers.get(handler) ?? handler));
  return page;
}

/** The smoke's tracked context opener, before Trusted Types init.
 * @type {WeakMap<import("@playwright/test").Browser, import("@playwright/test").Browser["newContext"]>} */
const beforeInit = new WeakMap();

/** @param {import("@playwright/test").Browser} browser */
export function watchlistBrowserBug(browser) {
  return browserBug(browser);
}

/** @param {import("@playwright/test").Browser} browser
 * @param {import("@playwright/test").BrowserContext} context */
async function initSmokeContext(browser, context) {
  if (beforeInit.has(browser)) await installTrustedTypes(context);
}

/** Give the caller custody before init. Its setup clock must never include a close that init
 * failure requires. A context that arrives after the acquisition step failed is closed uninitialized.
 * @param {import("@playwright/test").Browser} browser
 * @param {string} name
 * @param {{
 *   options?: import("@playwright/test").BrowserContextOptions,
 *   closeMs?: number,
 *   step?: ReturnType<typeof steps>["step"]
 * }} [config] */
export async function openOwnedContext(browser, name, { options, closeMs, step } = {}) {
  const open = beforeInit.get(browser);
  /** @type {Promise<import("@playwright/test").BrowserContext> | undefined} */
  let opening;
  const acquire = () => (opening = open ? open(options) : browser.newContext(options));
  /** @type {import("@playwright/test").BrowserContext} */
  let context;
  try {
    context = await (step ? step(acquire) : driverStep(`${name}: open context`, acquire(), 30_000));
  } catch (error) {
    // A timeout does not cancel creation. Dispose of a late context without running the case in it.
    void opening?.then((late) => closeContext(late, name, closeMs), () => {}).catch((cleanup) => {
      console.error("smoke late-context cleanup:", cleanup);
    });
    throw error;
  }
  const drains = [];
  contextDrains.set(context, drains);
  return {
    context,
    init: () => initSmokeContext(browser, context),
    close: () => withCleanup(() => cleanUp(...drains), () => closeContext(context, name, closeMs)),
  };
}

/** A case owns its context even if creating its first page fails.
 * @template T
 * @param {import("@playwright/test").Browser} browser
 * @param {string} name
 * @param {(context: import("@playwright/test").BrowserContext) => Promise<T>} run
 * @param {import("@playwright/test").BrowserContextOptions} [options]
 * @param {number} [closeMs] */
export async function withContext(browser, name, run, options, closeMs) {
  const { context, init, close } = await openOwnedContext(browser, name, { options, closeMs });
  return afterCleanup(() => withCleanup(async () => {
    try {
      await init();
      return await run(context);
    } catch (error) {
      preservePendingRequests(context, name, error);
      throw error;
    }
  }, close));
}

/** @template T
 * @param {import("@playwright/test").Browser} browser @param {string} name
 * @param {(page: import("@playwright/test").Page) => Promise<T>} run @param {number} [closeMs] */
export function withPage(browser, name, run, closeMs) {
  return withContext(browser, name, async (context) => run(await openPage(context, name)), undefined, closeMs);
}

/**
 * Work under one budget of `ms` that stops for good. Each step has what is left of the budget; a
 * step that settles after the budget has ended fails as one that ran out, though its result came
 * (a result that arrives late is no result), and once a step fails or runs out (or `end` is
 * called, or the time is up), no step starts. A step that ran out is left to end on its own, as
 * `within` leaves it. A handle a step returns is read in a step of its own.
 * @param {number} ms @param {string} what
 */
const steps = (ms, what) => {
  const until = performance.now() + ms;
  /** Why the work stopped, never empty once it has: an error without a message stops it too. */
  let over = "";
  /** @param {unknown} why */
  const stop = (why) => (over ||= (why instanceof Error ? why.message.split("\n")[0] : String(why ?? "")) || `${what}: a step failed`);
  /** Whether the work has stopped, marking it stopped once the time is up. */
  const stopped = () => {
    if (!over && performance.now() >= until) over = what;
    return over !== "";
  };
  /** @template T @param {() => Promise<T>} work @returns {Promise<T>} */
  const step = async (work) => {
    if (stopped()) throw new Error(over);
    /** @type {T} */
    let value;
    try {
      value = await within(until - performance.now(), what, work());
    } catch (error) {
      stop(error);
      throw error;
    }
    if (stopped()) throw new Error(over);
    return value;
  };
  return {
    /** Why the work stopped, or "" while it goes on. */
    get over() {
      return over;
    },
    /** Stops the work, for `why`, and throws it. @param {string} why @returns {never} */
    end(why) {
      stop(why);
      throw new Error(over);
    },
    step,
    /**
     * Calls `probe` every 50 ms, each call a step, until it returns something other than
     * `undefined` or `false`, and returns that.
     * @template T @param {() => Promise<T | undefined | false>} probe @returns {Promise<T>}
     */
    async poll(probe) {
      for (;;) {
        const got = await step(probe);
        if (got !== undefined && got !== false) return /** @type {T} */ (got);
        await step(() => new Promise((resolve) => setTimeout(resolve, 50)));
      }
    },
  };
};

/**
 * `probe`'s first answer other than `undefined` or `false` within `ms` (see `steps`), or null if
 * none came in time (a late one included) or a probe threw.
 * @template T @param {number} ms @param {() => Promise<T | undefined | false>} probe @returns {Promise<T | null>}
 */
const pollFor = (ms, probe) =>
  steps(ms, `nothing within ${ms} ms`)
    .poll(probe)
    .catch(() => null);

/**
 * Runs each of a case's cleanup steps in turn, the later ones even when one before them rejects,
 * then rejects with the first rejection, if there was one.
 * @param {...(() => unknown)} undo
 */
const cleanUp = async (...undo) => {
  /** @type {unknown[]} */
  const failed = [];
  for (const step of undo) {
    try {
      await step();
    } catch (error) {
      failed.push(error);
    }
  }
  if (failed.length) throw failed[0];
};

/** What `watchBusy` saw, once the mark has gone. @param {import("@playwright/test").Page} page */
const busyEnded = async (page) => {
  // A settled Playwright wait can miss the busy mark. A stuck driver cannot
  // establish anything about the mark, so don't catch the outer deadline.
  const handle = await driverStep("busyEnded: wait for busy to end", page.waitForFunction(
    () => /** @type {any} */ (window).__busy.then && /** @type {any} */ (window).__busy,
    undefined, { timeout: 5000 },
  ).catch(() => null), 6000);
  return handle
    ? driverStep("busyEnded: read busy handle", handle.jsonValue())
    : driverStep("busyEnded: read busy fallback", page.evaluate(() => /** @type {any} */ (window).__busy));
};

/**
 * Requests the browser's pages have sent and not finished, with when each was sent: printed when
 * a run throws (a page that never fires `load`), so the report says which one hangs (#232, #252).
 * A request leaves when it finishes or fails, or when its page or context closes.
 * @type {Map<import("@playwright/test").Request, { at: number, context: import("@playwright/test").BrowserContext }>}
 */
const inflight = new Map();
/** Requests removed by case teardown, kept only for the failure that triggered it.
 * @type {WeakMap<Error, import("@playwright/test").Request[]>} */
const failedRequests = new WeakMap();
/** This run's peak of requests in flight in one context (any origin, fulfilled ones too), how many were streams, and the one that made it (#1149). */
let busiest = { requests: 0, streams: 0, url: "" };
/** The page a request is for, or null for a service worker's, which has no frame. @param {import("@playwright/test").Request} r */
function pageOf(r) {
  try {
    return r.frame().page();
  } catch {
    return null;
  }
}
/** @param {import("@playwright/test").Browser} browser */
function track(browser) {
  /** @param {(r: import("@playwright/test").Request, at: { context: import("@playwright/test").BrowserContext }) => boolean} gone */
  const drop = (gone) => {
    for (const [r, at] of inflight) if (gone(r, at)) inflight.delete(r);
  };
  // `newPage` makes its context through `newContext`, so every context is watched here.
  const newContext = browser.newContext.bind(browser);
  browser.newContext = async (...args) => {
    const context = await newContext(...args);
    context.on("request", (r) => {
      inflight.set(r, { at: Date.now(), context });
      const mine = [...inflight].filter(([, at]) => at.context === context).map(([q]) => q);
      const streams = mine.filter((q) => q.resourceType() === "eventsource").length;
      if (mine.length > busiest.requests || (mine.length === busiest.requests && streams > busiest.streams)) {
        busiest = { requests: mine.length, streams, url: r.url() };
      }
    });
    context.on("requestfinished", (r) => inflight.delete(r));
    context.on("requestfailed", (r) => inflight.delete(r));
    context.on("page", (page) => page.on("close", () => drop((r) => pageOf(r) === page)));
    context.on("close", () => drop((_, at) => at.context === context));
    return context;
  };
}
/**
 * The app's pages require Trusted Types, so markup reaches the DOM from a string only through a
 * policy. The runtime has its own; the markup this test writes into a page to set up a case goes
 * through `__html`, a policy named `smoke`, which the watchlist allows when it runs with
 * `SMOKE_TRUSTED_TYPES=1`. A runtime sink that skipped its policy still throws.
 * @param {import("@playwright/test").Browser} browser
 */
function trusting(browser) {
  const newContext = browser.newContext.bind(browser);
  beforeInit.set(browser, newContext);
  browser.newContext = async (...args) => {
    const context = await newContext(...args);
    try {
      await initSmokeContext(browser, context);
    } catch (error) {
      // The caller never gets the context if its init script fails.
      try {
        await closeContext(context, "smoke context setup");
      } catch (cleanup) {
        console.error("smoke cleanup:", cleanup);
      }
      throw error;
    }
    return context;
  };
}

/** @param {import("@playwright/test").BrowserContext} context */
function installTrustedTypes(context) {
  return driverStep("install smoke Trusted Types init script", context.addInitScript(() => {
    /** @type {{ createHTML: (html: string) => unknown } | undefined} */
    let policy;
    Object.defineProperty(window, "__html", { value: (/** @type {string} */ html) => {
      // This init script also runs on redirect destinations where the test writes no markup.
      policy ??= /** @type {any} */ (globalThis).trustedTypes?.createPolicy("smoke", { createHTML: (/** @type {string} */ html) => html });
      return policy ? policy.createHTML(html) : html;
    } });
  }));
}
/**
 * What is still loading, oldest first, each with its context's and page's number, so a stalled
 * request can be told apart from the open streams that share its connections (#1149).
 * @param {import("@playwright/test").BrowserContext} [only]
 */
function pending(only) {
  const now = Date.now();
  /** @type {Map<import("@playwright/test").BrowserContext, { n: number, pages: Map<import("@playwright/test").Page, number> }>} */
  const contexts = new Map();
  return [...inflight]
    .filter(([, at]) => !only || only === at.context)
    .sort((a, b) => a[1].at - b[1].at)
    .map(([r, { at, context }]) => {
      let c = contexts.get(context);
      if (!c) contexts.set(context, (c = { n: contexts.size + 1, pages: new Map() }));
      const page = pageOf(r);
      if (page && !c.pages.has(page)) c.pages.set(page, c.pages.size + 1);
      return `  ${now - at}ms page ${c.n}.${page ? c.pages.get(page) : "worker"} ${r.method()} ${r.url()} (${r.resourceType()})`;
    });
}

/** Closing the context drops its requests from the suite's later failure report.
 * @param {import("@playwright/test").BrowserContext} context @param {string} name @param {unknown} error */
export function preservePendingRequests(context, name, error) {
  const loading = pending(context);
  if (loading.length) console.log(`[${engine}] ${name}: still loading before context cleanup:\n${loading.join("\n")}`);
  if (error instanceof Error && loading.length) {
    const requests = [...inflight].filter(([, at]) => at.context === context).map(([request]) => request);
    failedRequests.set(error, [...(failedRequests.get(error) ?? []), ...requests]);
  }
}

/**
 * Sends each GET still loading (but streams) again from Node, with the browser's headers but its
 * cookies (`headers()` leaves them out, and `allHeaders()` would ask the browser, which may be what
 * is stuck) and a 10 s bound, and says how long the server took: a fast answer here while the browser's waited says the
 * browser held the request, a slow one or none says the server or the machine did (#1149). A
 * request the smoke routed itself goes to the server here.
 * @param {import("@playwright/test").Request[]} [beforeCleanup]
 */
async function again(beforeCleanup = []) {
  /** @type {Map<string, Record<string, string>>} */
  const gets = new Map();
  for (const r of [...beforeCleanup, ...inflight.keys()]) {
    if (r.method() !== "GET" || r.resourceType() === "eventsource" || gets.has(r.url())) continue;
    // Headers fetch refuses to send, and ones the connection sets for itself.
    const headers = Object.fromEntries(Object.entries(r.headers()).filter(([name]) => !/^(host|connection|keep-alive|transfer-encoding|upgrade|expect|content-length)$/i.test(name)));
    gets.set(r.url(), headers);
  }
  return Promise.all(
    [...gets].map(async ([url, headers]) => {
      const start = Date.now();
      const outcome = await fetch(url, { headers, signal: AbortSignal.timeout(10_000) }).then(
        async (res) => (await res.arrayBuffer(), String(res.status)),
        (e) => (e instanceof Error ? e.name : String(e)),
      );
      return `  ${Date.now() - start}ms ${outcome} ${url}`;
    }),
  );
}

/** Whether the browser lets a navigation say when its address changes: the Navigation API with `precommitHandler`. */
function precommits() {
  return !!window.navigation && "NavigationPrecommitController" in window;
}

/**
 * Starts recording in `window.__addresses` every address the page has as its history entry
 * changes, the moment it changes (`currententrychange`). Returns how many history entries there
 * are when it starts, for the check to count the ones the navigation adds.
 */
function entriesWhileRecordingAddresses() {
  /** @type {string[]} */
  const addresses = [location.pathname];
  /** @type {any} */ (window).__addresses = addresses;
  const navigation = /** @type {any} */ (window).navigation;
  navigation?.addEventListener("currententrychange", () => addresses.push(location.pathname));
  return navigation?.entries().length ?? 0;
}

/** The launched browser owns every remaining context if a case's context.close stalls.
 * @param {import("@playwright/test").Browser} browser
 * @param {(browser: import("@playwright/test").Browser) => Promise<void>} run */
export function withSmokeBrowser(browser, run) {
  return withCleanup(async () => {
    track(browser);
    trusting(browser);
    try {
      await run(browser);
    } catch (error) {
      console.log(`[${engine}] still loading when it failed:\n${pending().join("\n") || "  nothing"}`);
      const repeated = await again(error instanceof Error ? failedRequests.get(error) : undefined)
        .catch((error) => [`  request diagnostic failed: ${error}`]);
      console.log(`[${engine}] the same requests sent now, outside the browser (#1149):\n${repeated.join("\n") || "  nothing"}`);
      console.log(`[${engine}] this run's peak of requests in flight in one context: ${busiest.requests} (${busiest.streams} streams), at ${busiest.url}`);
      throw error;
    }
  }, async () => {
    busiest = { requests: 0, streams: 0, url: "" };
    inflight.clear();
    await driverStep("close the smoke browser", browser.close(), 30_000);
  });
}

/** @param {(browser: import("@playwright/test").Browser) => Promise<void>} run */
export async function runSmoke(run) {
  await validateServer(base);
  engine = "http";
  await httpChecks(base, check);
  for (engine of names) {
    const browser = steady(await driverStep(`launch ${engine}`, engines[engine].launch({ headless: true, timeout: 30_000 }), 35_000), { gateInitialWebKitLoad: true });
    await withSmokeBrowser(browser, run);
  }
  if (skipped.length) console.log(`\n${skipped.length} skipped`);
  console.log(failures.length ? `\n${failures.length} failed:\n${failures.join("\n")}` : "\nall passed");
  process.exit(failures.length ? 1 : 0);
}

export { driverStep, withCleanup, base, swapped, shadowing, engine, seen, skip, check, watchBusy, busyEnded, precommits, entriesWhileRecordingAddresses, within, steps, pollFor, cleanUp };
