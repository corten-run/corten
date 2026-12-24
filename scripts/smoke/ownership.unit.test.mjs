import assert from "node:assert/strict";
import { runInNewContext } from "node:vm";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { namedFormNavigation, generatedFormViews, formSubmission } from "./forms.mjs";
import { liveRegionControls, streamRecovery } from "./live-streams.mjs";
import { partsInPatches, slowerPart } from "./parts.mjs";
import { appendPatches, patchAddress } from "./patches.mjs";
import { prefetch, navAlso, navAmp, navFar, navNul, navTies } from "./prefetch.mjs";
import { screenRead } from "./screen-read.mjs";
import { secondRuntime } from "./second-runtime.mjs";
import { styles } from "./styles.mjs";
import { queuedPage } from "./submit-queue.mjs";
import { svgNavigation } from "./svg-nav.mjs";
import { outsideCallers } from "./outside-callers.mjs";
import { trustedTypes } from "./trusted-types.mjs";
import { openOwnedContext, openPage } from "./helpers.mjs";
import { idleFeedDisconnect } from "./feeds.mjs";

const dataSaver = (browser) => prefetch(false, {}, [], browser, [], null, "no swaps");
const policy = (browser) => trustedTypes({ request: { get: async () => ({ headers: () => ({}) }) } }, browser);
const svg = (browser) => svgNavigation(browser, () => {}, "");
const callers = (browser) => outsideCallers(browser, () => {}, "");
const never = new Promise(() => {});

for (const run of [namedFormNavigation, generatedFormViews, formSubmission, liveRegionControls, appendPatches, patchAddress,
  dataSaver, navAlso, navAmp, navFar, navNul, navTies, screenRead, secondRuntime, styles, queuedPage, svg, callers, policy, idleFeedDisconnect]) {
  test(run.name + ": stalled first page closes its owning context", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    const entered = Promise.withResolvers();
    const newPage = () => { entered.resolve(); return never; };
    let closes = 0;
    const browser = {
      browserType: () => ({ name: () => "firefox" }),
      newPage,
      newContext: async () => ({ newPage, async addInitScript() {}, async close() { closes++; } }),
    };
    const result = run(browser).catch((e) => e);
    await Promise.race([entered.promise, result]);
    await nextTurn();
    t.mock.timers.tick(30_000);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), /.+: open page timed out after 30000 ms/);
    assert.equal(closes, 1);
  });
}

for (const step of ["open context", "install init script", "close context"]) {
  test("data saver: stalled " + step, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    let closes = 0;
    const context = {
      async addInitScript() { if (step === "install init script") await never; },
      async newPage() { return { on() {}, async goto() {}, async hover() {}, async waitForTimeout() {} }; },
      async close() { closes++; if (step === "close context") await never; },
    };
    const result = dataSaver({ newContext: async () => step === "open context" ? never : context }).catch((e) => e);
    await nextTurn();
    const ms = step === "install init script" ? 5000 : 30_000;
    t.mock.timers.tick(ms);
    const error = await Promise.race([result, nextTurn("pending")]);
    assert.equal(error?.message, `data saver: ${step} timed out after ${ms} ms`);
    assert.equal(closes, Number(step !== "open context"));
  });
}

for (const run of [namedFormNavigation, idleFeedDisconnect, dataSaver]) {
  test(run.name + ": a passing observation cannot precede a stalled close", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const lines = [];
    t.mock.method(console, "log", (line) => lines.push(line));
    let closing = false;
    const page = {
      on() {}, async goto() {}, async hover() {}, async waitForTimeout() {},
      async evaluate() { return run === idleFeedDisconnect ? { before: 0, open: 1, after: 0 } : true; },
    };
    const result = run({ newContext: async () => ({
      async addInitScript() {}, newPage: async () => page, close() { closing = true; return never; },
    }) }).catch((e) => e);
    await nextTurn();
    assert.ok(closing);
    const early = lines.filter((line) => line.startsWith("ok"));
    t.mock.timers.tick(30_000);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), /close context timed out/);
    assert.deepEqual(early, []);
    assert.ok(lines.some((line) => /^FAIL .*close context timed out/.test(line)));
  });
}

test("the idle feed's five-second deadline leaves no longer navigation timer", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const timers = t.mock.method(globalThis, "setTimeout");
  const clear = t.mock.method(globalThis, "clearTimeout");
  const result = idleFeedDisconnect({ newContext: async () => ({
    newPage: async () => ({ goto: () => never }), async close() {},
  }) }).catch((e) => e);
  await nextTurn();
  t.mock.timers.tick(5000);
  assert.match(String(await result), /idle feed: visit/);
  for (const call of timers.mock.calls)
    assert.ok(clear.mock.calls.some((c) => c.arguments[0] === call.result), "uncleared timer: " + call.arguments[1]);
});

for (const match of ["**/live/flaky", "**/live/resume*", "**/live/once", "**/news?q=0", "hover dwell"]) {
  test("shared routes release and remove only their own handler on failure: " + match, async (t) => {
    t.mock.method(console, "log", () => {});
    const failure = new Error("failed interaction");
    const routes = new Map();
    const removed = [];
    let held = false;
    let forwarded = false;
    const page = {
      async route(pattern, handler) {
        routes.set(pattern, handler);
        if (typeof pattern === "function" || pattern === "**/news?q=0") {
          held = true;
          void handler({ async continue() { forwarded = true; } });
        }
      },
      async unroute(pattern, handler) {
        if (routes.get(pattern) === handler) {
          removed.push(typeof pattern === "function" ? "hover dwell" : pattern);
          routes.delete(pattern);
        }
      },
      async evaluate(fn) {
        if (routes.has(match) && !held) throw failure;
        if (fn.name === "precommits") return match === "hover dwell";
        return "page -";
      },
      async waitForLoadState() {}, async waitForFunction() {}, async waitForRequest() {},
      async waitForEvent() {}, async getAttribute() {}, async textContent() {}, async waitForTimeout() {},
      async hover() { if (held) throw failure; }, async click() { if (held) throw failure; },
    };
    const run = match === "**/live/once" ? partsInPatches(page)
      : match.startsWith("**/live/") ? streamRecovery(page) : prefetch(true, page, []);
    await assert.rejects(run, (error) => error === failure);
    await nextTurn();
    assert.ok(removed.includes(match));
    assert.equal(routes.size, 0);
    assert.equal(forwarded, held);
  });
}

test("the two page write races clear their deadline after an early request", async (t) => {
  const { writeReached } = await import("./page-writes.mjs");
  const start = t.mock.method(globalThis, "setTimeout");
  const clear = t.mock.method(globalThis, "clearTimeout");
  assert.equal(await writeReached(Promise.resolve(true)), true);
  assert.equal(start.mock.callCount(), 1);
  assert.equal(clear.mock.calls[0].arguments[0], start.mock.calls[0].result);
});

test("both Trusted Types refusals clear their observation timer", async (t) => {
  t.mock.method(console, "log", () => {});
  const pending = new Set();
  const done = new Error("observed both submissions");
  const page = {
    on() {}, async route() {}, async goto() {}, async waitForFunction() {}, async waitForEvent() {},
    async evaluate(submit, other) {
      const document = {
        getElementById() { return null; },
        querySelector() { return { append() {}, source: { dispatchEvent() {} } }; },
        createElement() {
          return {
            setAttribute() {}, append() {}, remove() {}, click() {},
            addEventListener(_, listener) { listener({ detail: { status: 200 } }); },
          };
        },
      };
      await runInNewContext(`(${submit})(other)`, {
        other, document, window: {}, MessageEvent, location: {}, requestAnimationFrame: (f) => f(),
        setTimeout() { const id = {}; pending.add(id); return id; },
        clearTimeout(id) { pending.delete(id); },
      });
      throw done;
    },
  };
  await assert.rejects(policy({ newContext: async () => ({ newPage: async () => page, async close() {} }) }), (e) => e === done);
  assert.equal(pending.size, 0);
});

test("the deliberately unanswered part is released only after the observation", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  t.mock.method(console, "log", () => {});
  const events = [];
  let handle;
  const page = {
    on() {}, async route(_, handler) { handle = handler; },
    async goto() {
      void handle({ request: () => ({ headers: () => ({ corten: "action" }) }) }).then(() => events.push("released"));
    },
    async waitForTimeout() {},
    async unrouteAll() { events.push("observed"); },
  };
  const result = slowerPart({ newContext: async () => ({
    newPage: async () => page, async close() { events.push("close"); },
  }) });
  await nextTurn();
  t.mock.timers.tick(10_000);
  await result;
  assert.deepEqual(events, ["observed", "released", "close"]);
});

test("the live region fixture's supplied reporter waits for its page to close", async () => {
  const results = [];
  const error = new Error("second setup failed");
  let setups = 0;
  let closed = false;
  const page = {
    async setContent() { if (++setups === 2) throw error; },
    async evaluateHandle() { return { async evaluate() { return "Before"; }, async dispose() {} }; },
    locator() { return { async evaluate() {} }; },
  };
  await assert.rejects(liveRegionControls({ newContext: async () => ({
    newPage: async () => page, async close() { closed = true; },
  }) }, (_, ok) => results.push({ ok, closed })), (e) => e === error);
  assert.deepEqual(results, [{ ok: false, closed: true }]);
});

test("a guarded shared prefetch cannot report success after a caught continue deadline", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const lines = [];
  t.mock.method(console, "log", (line) => lines.push(line));
  const page = {
    async route(pattern, handler) {
      if (pattern === "**/news?q=0") void handler({ continue: () => never });
    },
    async unroute() {},
    async evaluate(fn) { return fn.name === "precommits" ? false : "page -"; },
    async waitForFunction() {}, async waitForRequest() {}, async waitForEvent() {}, async waitForTimeout() {},
    async getAttribute() {}, async hover() {}, async click() {},
  };
  const owner = await openOwnedContext({ newContext: async () => ({ newPage: async () => page, async close() {} }) }, "shared");
  const shared = await openPage(owner.context, "shared");
  const result = prefetch(true, shared, []).catch((e) => e);
  await nextTurn();
  t.mock.timers.tick(5000);
  const error = await Promise.race([result, nextTurn("pending")]);
  await assert.rejects(owner.close(), /continue .*timed out/);
  assert.match(String(error), /continue .*timed out/);
  const verdicts = lines.filter((line) => line.includes("a prefetch dropped before it answers is aborted"));
  assert.equal(verdicts.length, 1);
  assert.match(verdicts[0], /^FAIL .*continue .*timed out/);
});
