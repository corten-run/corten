import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { failedPartLink, heldSlowPart } from "./parts.mjs";
import { base, driverStep, reportChecksAfter, withCleanup, withPage, withSmokeBrowser } from "./helpers.mjs";
import { pageWrites, withHeldWriteModule } from "./page-writes.mjs";

test("a late read from the initial home draw cannot open the returned home draw's check", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const home = new URL("/", base);
  let match, handle, from, initial, removed = 0, closed = 0, aborted = 0, loads = 0;
  const requests = [];
  const observations = [];
  const deliver = (url, corten, isNavigationRequest = false) => {
    if (!match(url)) return Promise.resolve();
    return handle({
      request: () => ({ url: () => url.href, headers: () => ({ corten }), method: () => "GET", isNavigationRequest: () => isNavigationRequest }),
      async fetch() {
        return { headers: () => ({}), text: async () => '<template data-corten-read-now data-from="/"></template>' };
      },
      async fulfill({ body }) { from = new URL(body.match(/data-from="([^"]+)"/)[1], home); },
      async abort() { aborted++; },
    });
  };
  const page = Object.assign(new EventEmitter(), {
    async route(pattern, handler) { match = pattern; handle = handler; },
    async unroute(pattern, handler) {
      assert.equal(pattern, match);
      assert.equal(handler, handle);
      removed++;
    },
    async goto() {
      assert.equal(++loads, 1, "a missing return read must stop before the next draw");
      await deliver(home, undefined, true);
      initial = from;
      requests.push(deliver(initial, "action"));
    },
    async click(selector) {
      if (!selector.includes('href="/"')) return;
      await deliver(home, "nav");
      // The new placeholder can be busy even though only another request from the first draw
      // has reached the route. The new draw's read is still missing.
      requests.push(deliver(initial, "action"));
    },
    async waitForFunction() {},
    async evaluate() { return { from: from.href, busy: "true", failed: null, line: true, link: false }; },
  });
  const browser = { async newContext() { return { async newPage() { return page; }, async close() { closed++; } }; } };
  const done = withPage(browser, "late picks read control", (page) =>
    heldSlowPart(page, true, "", (...observation) => observations.push(observation)));
  const refused = assert.rejects(done, /no matching picks read and placeholder for the return draw within 5 s/);
  await nextTurn();
  assert.equal(requests.length, 2);
  assert.deepEqual(observations.map(([, ok]) => ok), [true]);
  assert.equal(aborted, 0);
  assert.equal(closed, 0);
  t.mock.timers.tick(5000);
  await refused;
  await Promise.all(requests);
  assert.equal(aborted, 2, "finally releases both held routes");
  assert.equal(removed, 1);
  assert.equal(closed, 1);
  assert.equal(page.listenerCount("request"), 0);
  assert.equal(observations.length, 1, "no return check is reported from the stale request");
});

test("an early quoted import heard after the press cannot open the write-answer hold", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const early = new URL("/assets/scripts/quoted.js", base);
  const module = new URL("/assets/scripts/smoke_write_control.js", base);
  let match, handle, seen = 0, removed = 0, closed = 0, left = 0;
  const page = {
    async evaluate() { return module.href; },
    async route(pattern, handler) { match = pattern; handle = handler; },
    async unroute(pattern, handler) {
      assert.equal(pattern, match);
      assert.equal(handler, handle);
      removed++;
    },
  };
  const browser = { async newContext() { return { async newPage() { return page; }, async close() { closed++; } }; } };
  const done = withPage(browser, "early script control", (page) =>
    withHeldWriteModule(page, "smoke_write_control", async (waitForModule) => {
      await waitForModule(async () => {
        // Deliver the pre-press request only now, as a late driver notification. No import from
        // the pressed write's answer reaches this route.
        seen++;
        if (match(early)) void handle({
          request: () => ({ method: () => "GET", resourceType: () => "script", url: () => early.href }),
          async fulfill() {},
        });
      });
      left++;
    }));
  const refused = assert.rejects(done, /the pressed write did not request its answer's module within 5 s/);
  await nextTurn();
  assert.equal(seen, 1);
  assert.equal(closed, 0);
  t.mock.timers.tick(5000);
  await refused;
  assert.equal(left, 0, "no navigation starts without the actual write module");
  assert.equal(removed, 1);
  assert.equal(closed, 1);
});

for (const stuck of ["route", "close"]) {
  test(`whole-place write names its stuck ${stuck} and starts cleanup within the bound`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const never = new Promise(() => {});
    let closing = 0;
    let failure;
    let browserClosed = false;
    let contextOpen = false;
    const routes = [];
    const context = {
      on() {},
      async addInitScript() {},
      async newPage() { return own; },
      async close() {
        closing++;
        if (stuck === "close") await never;
        contextOpen = false;
      },
    };
    const own = {
      async route(_match, handle) {
        if (stuck === "route") await never;
        routes.push(handle);
      },
      async goto() {},
      async evaluate() { return { path: "/news", hash: "#briefing" }; },
      async click() {
        await routes[1]({ request: () => ({ headers: () => ({ corten: "page" }) }), async fulfill() {} });
      },
      async waitForFunction() {},
    };
    const browser = {
      async newContext() { contextOpen = true; return context; },
      async close() { browserClosed = true; contextOpen = false; },
    };
    const shared = { async evaluate() { return true; } };
    void withSmokeBrowser(browser, (managed) => pageWrites(shared, managed)).catch((error) => { failure = error; });
    await nextTurn();
    t.mock.timers.tick((stuck === "route" ? 5000 : 30_000) - 1);
    await nextTurn();
    assert.equal(failure, undefined);
    assert.equal(contextOpen, true);
    assert.equal(browserClosed, false);
    t.mock.timers.tick(1);
    await nextTurn();
    assert.ok(failure, "the case must reject without waiting for the stuck driver call");
    assert.match(failure.message, stuck === "route" ? /whole-place.*install.*\/whole-write/ : /whole-place.*close context/);
    assert.equal(closing, 1);
    assert.equal(browserClosed, true);
    assert.equal(contextOpen, false);
  });
}

test("Trusted Types init that never acknowledges closes its context before the case opens a page", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const init = Promise.withResolvers();
  let pages = 0, closed = 0, browserClosed = false, failure;
  const context = {
    on() {},
    addInitScript() { return init.promise; },
    async newPage() { pages++; },
    async close() { closed++; },
  };
  const browser = { async newContext() { return context; }, async close() { browserClosed = true; } };
  void withSmokeBrowser(browser, (managed) => withPage(managed, "init control", async () => {
    assert.fail("a context whose init script stalled cannot run the case");
  })).catch((error) => { failure = error; });
  await nextTurn();
  t.mock.timers.tick(4999);
  await nextTurn();
  assert.equal(failure, undefined);
  assert.equal(closed, 0);
  t.mock.timers.tick(1);
  await nextTurn();
  assert.ok(failure, "the case must reject without waiting for the stuck init script");
  assert.match(failure.message, /install smoke Trusted Types init script timed out after 5000 ms/);
  assert.equal(pages, 0);
  assert.equal(closed, 1);
  assert.equal(browserClosed, true);
  init.reject(new Error("init command rejected after the close"));
  await nextTurn();
});

test("a stalled Trusted Types init remains primary when its context close also stalls", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const never = new Promise(() => {});
  const log = t.mock.method(console, "error", () => {});
  let failure, closing = 0, browserClosed = false;
  const context = {
    on() {},
    addInitScript: () => never,
    async newPage() { assert.fail("a context whose init script stalled cannot open a page"); },
    close() { closing++; return never; },
  };
  const browser = { async newContext() { return context; }, async close() { browserClosed = true; } };
  void withSmokeBrowser(browser, (managed) => withPage(managed, "init and close control", async () => {
    assert.fail("a context whose init script stalled cannot run the case");
  })).catch((error) => { failure = error; });
  await nextTurn();
  t.mock.timers.tick(5000);
  await nextTurn();
  assert.equal(closing, 1);
  assert.equal(failure, undefined);
  t.mock.timers.tick(25_000);
  await nextTurn();
  assert.equal(failure, undefined, "the acquisition deadline must not replace the init failure");
  t.mock.timers.tick(5000);
  await nextTurn();
  assert.ok(failure);
  assert.match(failure.message, /install smoke Trusted Types init script timed out after 5000 ms/);
  assert.equal(log.mock.callCount(), 1);
  assert.match(log.mock.calls[0].arguments[1].message, /init and close control: close context timed out after 30000 ms/);
  assert.equal(browserClosed, true);
});

for (const closeStalls of [false, true]) {
  test(`write observations are reported only after context close ${closeStalls ? "times out" : "succeeds"}`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const closing = Promise.withResolvers();
    const log = t.mock.method(console, "log", () => {});
    const context = { async newPage() { return {}; }, close: () => closing.promise };
    const browser = { async newContext() { return context; } };
    const run = reportChecksAfter((record) => withPage(browser, "write control", async () => {
      record("patch draw control", true, "drawn");
      record("return draw control", !closeStalls, closeStalls ? "return navigation failed" : "returned");
    }, 5000));
    const result = closeStalls ? assert.rejects(run, /write control: close context timed out after 5000 ms/) : run;
    await nextTurn();
    t.mock.timers.tick(4999);
    await nextTurn();
    assert.equal(log.mock.callCount(), 0);
    if (closeStalls) t.mock.timers.tick(1);
    else closing.resolve();
    await result;
    const lines = log.mock.calls.map((call) => call.arguments[0]);
    assert.equal(lines.length, 2);
    assert.match(lines[0], closeStalls ? /^FAIL .*patch draw control.*close context timed out/ : /^ok .*patch draw control.*drawn/);
    assert.match(lines[1], closeStalls ? /^FAIL .*return draw control.*return navigation failed.*close context timed out/ : /^ok .*return draw control.*returned/);
  });
}

test("a stored alerts failure is reported even when unroute times out", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const log = t.mock.method(console, "log", () => {});
  const never = new Promise(() => {});
  let stopped = "";
  const done = assert.rejects(reportChecksAfter((record) => withCleanup(async () => {
    stopped = "no read held within 5 s";
  }, async () => {
    try {
      await driverStep("slow alerts read: remove route", never);
    } catch (error) {
      if (stopped) record("alerts repeat the cancelled read", false, stopped);
      throw error;
    }
  })), /slow alerts read: remove route timed out after 5000 ms/);
  await nextTurn();
  t.mock.timers.tick(4999);
  await nextTurn();
  assert.equal(log.mock.callCount(), 0);
  t.mock.timers.tick(1);
  await done;
  assert.equal(log.mock.callCount(), 1);
  assert.match(log.mock.calls[0].arguments[0], /^FAIL .*alerts repeat the cancelled read.*no read held within 5 s.*remove route timed out/);
});

for (const stuck of ["context", "page"]) {
  test(`owned page never enters the case after a stalled ${stuck} opens late`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const opening = Promise.withResolvers();
    let pages = 0, closed = 0;
    const page = {};
    const context = {
      newPage() { pages++; return stuck === "page" ? opening.promise : Promise.resolve(page); },
      async close() { closed++; },
    };
    const browser = { newContext: () => stuck === "context" ? opening.promise : Promise.resolve(context) };
    const failed = assert.rejects(withPage(browser, "owned open", async () => {
      assert.fail("late setup cannot run the case");
    }), new RegExp(`owned open: open ${stuck} timed out after 30000 ms`));
    await nextTurn();
    t.mock.timers.tick(30_000);
    await failed;
    assert.equal(closed, stuck === "page" ? 1 : 0);
    opening.resolve(stuck === "page" ? page : context);
    await nextTurn();
    assert.equal(closed, 1);
    assert.equal(pages, stuck === "page" ? 1 : 0);
  });
}

test("owned page closes after a successful case and after a rejected case; cleanup cannot mask the rejection", async (t) => {
  const page = {};
  const original = new Error("case rejected");
  const cleanup = new Error("close rejected");
  const report = t.mock.method(console, "error", () => {});
  const calls = [];
  const context = {
    async newPage() { calls.push("page"); return page; },
    async close() {
      calls.push("close");
      if (calls.includes("failed case")) throw cleanup;
    },
  };
  const browser = { async newContext() { calls.push("context"); return context; } };
  assert.equal(await withPage(browser, "success", async (opened) => {
    assert.equal(opened, page);
    calls.push("passed case");
    return "receipt";
  }), "receipt");
  await assert.rejects(withPage(browser, "failure", async () => {
    calls.push("failed case");
    throw original;
  }), (error) => error === original);
  assert.deepEqual(calls, ["context", "page", "passed case", "close", "context", "page", "failed case", "close"]);
  assert.deepEqual(report.mock.calls.map((call) => call.arguments), [["smoke cleanup:", cleanup]]);
});

test("failure reporting still diagnoses a request dropped by closing its owned context", async (t) => {
  const context = Object.assign(new EventEmitter(), {
    async newPage() { return {}; },
    async addInitScript() {},
    async close() { this.emit("close"); },
  });
  const browser = { async newContext() { return context; }, async close() {} };
  const error = new Error("case rejected with a request in flight");
  const url = "http://127.0.0.1/pending-smoke-fixture";
  const output = t.mock.method(console, "log", () => {});
  const retry = t.mock.method(globalThis, "fetch", async () => new Response("answer"));
  await assert.rejects(withSmokeBrowser(browser, (managed) => withPage(managed, "diagnostics", async () => {
    context.emit("request", {
      method: () => "GET", resourceType: () => "fetch", url: () => url, headers: () => ({}),
    });
    throw error;
  })), (actual) => actual === error);
  assert.equal(retry.mock.callCount(), 1);
  assert.equal(retry.mock.calls[0].arguments[0], url);
  assert.match(output.mock.calls[0].arguments[0], /diagnostics: still loading before context cleanup:[\s\S]*GET .*pending-smoke-fixture/);
});

for (const closeStalls of [false, true]) {
  test(`failed-part keeps an immediate Trusted Types rejection when close ${closeStalls ? "stalls" : "succeeds"}`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const never = new Promise(() => {});
    let failure, inits = 0, closes = 0, pages = 0, browserClosed = false;
    const context = {
      on() {},
      async addInitScript() {
        inits++;
        throw new Error("Trusted Types init rejected immediately");
      },
      async newPage() { pages++; },
      async close() {
        closes++;
        if (closeStalls) await never;
      },
    };
    const browser = { async newContext() { return context; }, async close() { browserClosed = true; } };
    const run = withSmokeBrowser(browser, async (managed) => {
      failure = await failedPartLink(managed);
    });
    await nextTurn();
    assert.equal(inits, 1);
    assert.equal(closes, 1);
    if (closeStalls) {
      t.mock.timers.tick(4999);
      await nextTurn();
      assert.equal(failure, undefined);
      t.mock.timers.tick(1);
      await nextTurn();
    }
    const settledWithinCloseBudget = failure !== undefined;
    if (!settledWithinCloseBudget) {
      // On the old path the acquisition timer, not the close timer, settles the case.
      t.mock.timers.tick(5000);
      await nextTurn();
    }
    assert.match(failure ?? "", /set up the failed part: Trusted Types init rejected immediately/);
    assert.equal(settledWithinCloseBudget, true);
    if (closeStalls) assert.match(failure, /; close the failed-part context: .*timed out after 5000 ms/);
    else assert.doesNotMatch(failure, /; close the failed-part context:/);
    await run;
    assert.equal(closes, 1);
    assert.equal(pages, 0);
    assert.equal(browserClosed, true);
  });
}

for (const pending of ["context", "page"]) {
  test(`failed-part setup closes its tracked context when opening the ${pending} times out`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const started = Promise.withResolvers();
    const release = Promise.withResolvers();
    let closed = 0;
    let inits = 0;
    let pages = 0;
    const context = {
      on() {},
      async addInitScript() { inits++; },
      async newPage() {
        pages++;
        if (pending === "page") {
          started.resolve();
          await release.promise;
        }
        return { context: () => context };
      },
      async close() { closed++; },
    };
    const browser = {
      async newContext() {
        if (pending === "context") {
          started.resolve();
          await release.promise;
        }
        return context;
      },
      async close() {},
    };

    let failure;
    const run = withSmokeBrowser(browser, async (managed) => {
      failure = await failedPartLink(managed);
    });
    await started.promise;
    t.mock.timers.tick(10_000);
    await run;
    assert.match(failure, /failed-part setup timed out/);
    assert.equal(closed, pending === "page" ? 1 : 0);

    release.resolve();
    await nextTurn();
    assert.equal(closed, 1);
    assert.equal(inits, pending === "page" ? 1 : 0, "do not initialize a late context");
    assert.equal(pages, pending === "page" ? 1 : 0, "do not open a page in a late context");
  });
}
