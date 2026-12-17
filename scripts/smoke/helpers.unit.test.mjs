import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { base, driverStep, within, holdReply, withRoutes, busyEnded, watchBusy, withPage } from "./helpers.mjs";
import { handlerEncoding } from "./handler-arguments.mjs";
import { liveRegion } from "./live-region.mjs";
import { partReads } from "./parts.mjs";
import { pageWrites } from "./page-writes.mjs";

const stuck = () => new Promise(() => {});

for (const [label, run, operation] of [
  ["handlerEncoding", () => handlerEncoding({ request: { get: async () => ({ text: stuck }) } })],
  ["liveRegion", () => liveRegion({ evaluateHandle: stuck }, "message")],
  ["liveRegion", () => liveRegion({ evaluateHandle: async () => ({ evaluate: stuck }) }, "message"), "handle evaluation"],
  ["watchBusy", () => watchBusy({ evaluate: stuck }, "form")],
  ["busyEnded", () => busyEnded({ waitForFunction: async () => ({ jsonValue: stuck }) })],
  ["busyEnded", () => busyEnded({ waitForFunction: async () => { throw Error(); }, evaluate: stuck }), "fallback read"],
  ["partReads", () => partReads({ async waitForSelector() {}, $$: stuck })],
  ["pageWrites", () => pageWrites({ evaluate: stuck })],
]) {
  test(label + ": a stalled " + (operation ?? "driver read") + " fails by name", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const result = run().catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(30_000);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), new RegExp(label + ".*timed out"));
  });
}

test("a stuck busy wait cannot pass by reading a later snapshot", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let reads = 0;
  const result = busyEnded({
    waitForFunction: stuck,
    async evaluate() { reads++; return { with: true, then: {} }; },
  }).catch((e) => e);
  t.mock.timers.tick(6000);
  assert.match(String(await Promise.race([result, nextTurn("pending")])), /busyEnded: wait for busy to end timed out/);
  assert.equal(reads, 0);
});

test("missing picks stops before the dependent read", async () => {
  const failure = new Error("picks did not arrive");
  await assert.rejects(partReads({
    async waitForSelector() { throw failure; },
    async $$() { assert.fail("read before readiness"); },
  }), (e) => e === failure);
});

for (const method of ["fetch", "fulfill", "continue", "fallback", "abort"]) {
  test("a stalled route " + method + " stops its dependent read and closes the context", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    let respond;
    let closes = 0;
    const page = {
      async route(_, handler) { respond = handler; },
      async evaluate() {
        void respond({ [method]: stuck, ...(method === "abort" ? {} : { async abort() {} }) });
        return stuck();
      },
    };
    const browser = { newContext: async () => ({ newPage: async () => page, async close() { closes++; } }) };
    const result = withPage(browser, "case reply", async (p) => {
      await p.route("**/case", (route) => route[method]().catch(() => {}));
      await p.evaluate(() => {});
    }).catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(5000);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), new RegExp("case reply.*" + method + ".*timed out"));
    assert.equal(closes, 1);
  });
}

for (const method of ["route", "unroute", "evaluate", "click", "waitForSelector", "waitForEvent", "goto", "reload"]) {
  test("the owned page bounds " + method + " and closes on timeout", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    let closed = false;
    const browser = { newContext: async () => ({
      newPage: async () => ({ [method]: stuck }), async close() { closed = true; },
    }) };
    const result = withPage(browser, "read control", (page) => page[method]("fixture", () => {})).catch((e) => e);
    await nextTurn();
    const ms = method.endsWith("route") ? 5000 : ["goto", "reload"].includes(method) ? 95_000 : 30_000;
    t.mock.timers.tick(ms);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), new RegExp("read control: " + method + " timed out"));
    assert.equal(closed, true);
  });
}

for (const phase of ["initial", "after"]) {
  test("live region preserves " + phase + " evaluation failure when disposal also fails", async (t) => {
    const original = new Error("evaluation failed");
    const cleanup = new Error("disposal failed");
    const logged = t.mock.method(console, "error", () => {});
    let disposed = 0;
    let first = true;
    const page = { evaluateHandle: async () => ({
      async evaluate() {
        if (first && phase === "after") { first = false; return "before"; }
        throw original;
      },
      async dispose() { disposed++; throw cleanup; },
    }) };
    await assert.rejects(async () => (await liveRegion(page, "message")).stayed(), (e) => e === original);
    assert.equal(disposed, 1);
    assert.equal(logged.mock.calls[0].arguments[1], cleanup);
  });
}

for (const fault of ["late reply", "stuck callback", "caught driver timeout"]) {
  test("context teardown observes a " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    let respond;
    const order = [];
    const gate = Promise.withResolvers();
    const page = {
      async route(_, handle) { respond = handle; },
      evaluate: stuck,
    };
    const browser = { newContext: async () => ({
      newPage: async () => page, async close() { order.push("close"); },
    }) };
    const result = withPage(browser, "callback", async (p) => {
      if (fault === "caught driver timeout") {
        await p.evaluate(() => true).catch(() => {});
        return;
      }
      await p.route("**/post", async (route) => {
        await gate.promise;
        await route.fulfill({});
      });
      void respond({ async fulfill() { order.push("reply"); throw Error("late failure"); } });
    }).catch((e) => e);
    await nextTurn();
    if (fault === "late reply") gate.resolve();
    else t.mock.timers.tick(30_000);
    const error = await Promise.race([result, nextTurn("pending")]);
    assert.match(String(error), fault === "late reply" ? /late failure/ :
      fault === "stuck callback" ? /callback: drain route callbacks timed out/ : /callback: evaluate timed out/);
    assert.deepEqual(order, fault === "late reply" ? ["reply", "close"] : ["close"]);
  });
}

test("a stalled queue keyboard.type releases the waiting reply and closes", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const order = [];
  let handle;
  const page = { keyboard: { type: stuck }, async route(_, handler) { handle = handler; } };
  const result = withPage({ newContext: async () => ({
    newPage: async () => page, async close() { order.push("close"); },
  }) }, "queue", async (p) => {
    const pressed = Promise.withResolvers();
    await p.route("**/queue*", async (route) => {
      await pressed.promise;
      await route.fulfill({});
    });
    void handle({ async fulfill() { order.push("reply"); } });
    try { await p.keyboard.type("1e"); } finally { pressed.resolve(); }
  }).catch((e) => e);
  await nextTurn();
  t.mock.timers.tick(30_000);
  assert.match(String(await Promise.race([result, nextTurn("pending")])), /queue: keyboard.type timed out/);
  assert.deepEqual(order, ["reply", "close"]);
});

test("a held reply is released on an early failure before the page closes", async (t) => {
  const events = [];
  let respond;
  const page = { async route(_, handler) { respond = handler; } };
  const browser = { newContext: async () => ({
    newPage: async () => page, async close() { events.push("close"); },
  }) };
  const failure = new Error("click failed");
  await assert.rejects(withPage(browser, "held write", async (p) => {
    const hold = holdReply(p);
    await p.route("**/write", async (route) => {
      await hold.promise;
      await route.fulfill({});
    });
    void respond({ async fulfill() { events.push("reply"); } });
    throw failure;
  }), (e) => e === failure);
  assert.deepEqual(events, ["reply", "close"]);
});

test("a partial shared route install removes both handlers and keeps the first error", async (t) => {
  const failed = new Error("second install failed");
  const handlers = new Map();
  const secondary = t.mock.method(console, "error", () => {});
  const page = {
    async route(match, handler) {
      handlers.set(match, handler);
      if (handlers.size === 2) throw failed;
    },
    async unroute(match, handler) {
      assert.equal(handler, handlers.get(match));
      handlers.delete(match);
      if (match === "second") throw new Error("second removal failed");
    },
  };
  await assert.rejects(withRoutes(page, "paired routes", async (routes) => {
    await routes.install("first", async () => {});
    await routes.install("second", async () => {});
  }), (e) => e === failed);
  assert.equal(handlers.size, 0);
  assert.match(String(secondary.mock.calls[0].arguments[1]), /second removal failed/);
});

test("a hold created by an in-flight route during teardown is released too", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const ready = Promise.withResolvers();
  const events = [];
  let handle;
  const result = withPage({ newContext: async () => ({
    newPage: async () => ({ async route(_, handler) { handle = handler; } }), async close() { events.push("close"); },
  }) }, "late hold", async (page) => {
    await page.route("**/fixture", async () => {
      await ready.promise;
      await holdReply(page).promise;
      events.push("released");
    });
    void handle({});
  });
  await nextTurn();
  ready.resolve();
  await nextTurn();
  t.mock.timers.tick(10_000);
  await result;
  assert.deepEqual(events, ["released", "close"]);
});

test("a written page cannot pass when its delayed reply fails after the body read", async (t) => {
  const lines = [];
  t.mock.method(console, "log", (line) => lines.push(line));
  const events = [];
  let handle;
  const answer = Promise.withResolvers();
  const error = new Error("write reply lost");
  const page = {
    async route(_, handler) { handle = handler; },
    async goto() {}, async waitForFunction() {},
    async evaluate() { return { brand: events.length ? "Watchlist, written" : "Watchlist", same: true, path: "/smoke/written", title: "Written | Watchlist" }; },
    async click() {
      events.push("press");
      const request = { method: () => "POST", url: () => new URL("/smoke/written", base).href, headers: () => ({ corten: "action" }), failure: () => null };
      void handle({
        request: () => request,
        fetch: async () => ({ headers: () => ({ "corten-shell": "1" }), status: () => 200, text: () => answer.promise }),
        async fulfill() { events.push("reply"); throw error; },
      });
    },
  };
  const browser = { newContext: async () => ({
    newPage: async () => page, async close() { events.push("close"); },
  }) };
  const result = pageWrites({ async evaluate() { return false; } }, browser).catch((e) => e);
  await nextTurn();
  assert.deepEqual(events, ["press"]);
  answer.resolve("body");
  assert.equal(await Promise.race([result, nextTurn("pending")]), error);
  assert.deepEqual(events, ["press", "reply", "close"]);
  assert.equal(lines.filter((line) => line.startsWith("ok")).length, 0);
});

for (const late of ["evaluate", "fulfill"]) {
  test("a callback starting " + late + " during drain leaves no driver timer", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const start = t.mock.method(globalThis, "setTimeout");
    const clear = t.mock.method(globalThis, "clearTimeout");
    let handle;
    const gate = Promise.withResolvers();
    const run = withPage({ newContext: async () => ({
      newPage: async () => ({ async route(_, handler) { handle = handler; }, evaluate: stuck }), async close() {},
    }) }, "late command", async (page) => {
      await page.route("**/late", async (route) => {
        await gate.promise;
        if (late === "evaluate") await page.evaluate(() => true);
        else await route.fulfill({});
      });
      void handle({ fulfill: stuck });
    }).catch((error) => error);
    await nextTurn();
    t.mock.timers.tick(9500);
    gate.resolve();
    await nextTurn();
    t.mock.timers.tick(500);
    assert.match(String(await run), /late command: drain route callbacks timed out/);
    for (const call of start.mock.calls)
      assert.ok(clear.mock.calls.some((c) => c.arguments[0] === call.result), "uncleared timer: " + call.arguments[1]);
  });
}

test("a throwing route stays primary when a second callback never drains", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const diagnostics = [];
  t.mock.method(console, "error", (...args) => diagnostics.push(args.join(" ")));
  const primary = new Error("primary route error");
  let respond, closed = false;
  const page = { async route(_, handler) { respond = handler; } };
  const browser = { newContext: async () => ({ newPage: async () => page, async close() { closed = true; } }) };
  const result = withPage(browser, "competing callbacks", async (p) => {
    await p.route("**/case", async (route) => {
      if (route.first) throw primary;
      await stuck();
    });
    void respond({ first: true });
    void respond({});
  }).catch((e) => e);
  await nextTurn();
  t.mock.timers.tick(10_000);
  assert.equal(await Promise.race([result, nextTurn("pending")]), primary);
  assert.match(diagnostics.join("\n"), /competing callbacks: drain route callbacks timed out/);
  assert.equal(closed, true);
});

for (const method of ["route", "unroute"]) {
  test("shorter cleanup cancels the outstanding " + method + " timer", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const start = t.mock.method(globalThis, "setTimeout");
    const clear = t.mock.method(globalThis, "clearTimeout");
    const run = withPage({ newContext: async () => ({
      newPage: async () => ({ [method]: stuck }), async close() {},
    }) }, "shorter cleanup", (page) => within(3000, "outer deadline", page[method]("**/fixture", async () => {}))).catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(3000);
    assert.match(String(await run), /outer deadline/);
    for (const call of start.mock.calls)
      assert.ok(clear.mock.calls.some((c) => c.arguments[0] === call.result), "uncleared timer: " + call.arguments[1]);
  });
}

for (const method of ["evaluate", "keyboard.press", "mouse.move"]) {
  test("the guard keeps an equal case deadline for " + method, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const page = { evaluate: stuck, keyboard: { press: stuck }, mouse: { move: stuck } };
    const result = withPage({ newContext: async () => ({
      newPage: async () => page, async close() {},
    }) }, "Watchlist startup", async (p) => {
      const work = method === "evaluate" ? p.evaluate(() => true) :
        method === "keyboard.press" ? p.keyboard.press("Enter") : p.mouse.move(0, 0);
      // Inspect the guard's recorded error, even when the caller catches the deadline.
      await driverStep("edit form: " + method, work, 30_000).catch(() => {});
    }).catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(30_000);
    assert.equal((await result)?.message, "edit form: " + method + " timed out after 30000 ms");
  });
}
