import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { base } from "./helpers.mjs";
import { currentLinks, earlyNavigation, fragmentTargets, guardedNavigation, redirects } from "./navigation.mjs";

for (const fault of ["route stalls", "navigation fails", "close stalls", "none"]) {
  test("offsite redirect fixture: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const navigationFailure = new Error("navigation failed");
    const nextCase = new Error("next fixture is outside this control");
    const never = () => new Promise(() => {});
    const listeners = new Map();
    let handler, pattern;
    const away = {
      on(event, listener) { listeners.set(event, listener); },
      async route(match, respond) {
        pattern = match;
        calls.push("install route");
        handler = respond;
        if (fault === "route stalls") await never();
      },
      async unroute(match, respond) {
        assert.equal(match, pattern);
        assert.equal(respond, handler);
        calls.push("remove route");
      },
      async goto() {
        calls.push("navigate");
        if (fault === "navigation fails") throw navigationFailure;
        listeners.get("request")({ url: () => new URL("/news/acme-outlook/read", base).href });
      },
      async hover() {},
      async waitForTimeout() {},
      async waitForRequest() {},
      async evaluate() {},
      async waitForURL() {},
      url: () => "/markets/acme-outlook#guidance",
      close: () => context.close(),
    };
    const context = {
      async newPage() { return away; },
      async close() {
        calls.push("close context");
        if (fault === "close stalls") await never();
        calls.push("closed context");
      },
    };
    const browser = { async newContext() { return context; }, async newPage() { return away; } };
    const page = { async goBack() { throw nextCase; } };
    const result = redirects(browser, () => false, page).then(() => "resolved", (error) => error);
    await nextTurn();
    if (fault === "route stalls" || fault === "close stalls") {
      assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
      assert.equal(output.some((line) => line.startsWith("ok")), false);
      t.mock.timers.tick(fault === "route stalls" ? 5_000 : 30_000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      const step = fault === "route stalls" ? "install route timed out after 5000 ms" : "close context timed out after 30000 ms";
      assert.equal(outcome?.message, "offsite redirect: " + step);
    } else {
      assert.equal(await result, fault === "navigation fails" ? navigationFailure : nextCase);
      assert.equal(output.filter((line) => line.startsWith("ok")).length, fault === "none" ? 3 : 0);
    }
    assert.deepEqual(calls, [
      "install route", ...(fault === "route stalls" ? [] : ["navigate"]), "remove route", "close context",
      ...(fault === "close stalls" ? [] : ["closed context"]),
    ]);
  });
}

for (const fault of ["rewritten route stalls", "rewritten context close stalls", "none"]) {
  test("retained sector fixtures: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const never = () => new Promise(() => {});
    const browser = { async newContext() {
      const name = ["away", "plain", "rewritten", "write"][calls.filter((call) => call.endsWith(": open")).length];
      calls.push(name + ": open");
      let handler;
      let matcher;
      const context = {
        async close() {
          calls.push(name + ": close");
          if (name === "rewritten" && fault === "rewritten context close stalls") await never();
        },
        async newPage() {
          return {
            on() {},
            context: () => context,
            async route(match, respond) {
              [matcher, handler] = [match, respond];
              calls.push(name + ": route");
              if (name === "rewritten" && fault === "rewritten route stalls") await never();
            },
            async unroute(match, respond) {
              assert.equal(match, matcher);
              assert.equal(respond, handler);
              calls.push(name + ": unroute");
            },
            async goto() {},
            async hover() {},
            async waitForTimeout() {},
            async waitForRequest() {},
            async waitForURL() {},
            async waitForFunction() {},
            async evaluate() { return true; },
            async focus() {},
            async click() {},
            keyboard: { async press() {} },
            url: () => "/markets/acme-outlook#guidance",
          };
        },
      };
      return context;
    } };
    const shared = { async goBack() {}, async goForward() {}, async waitForFunction() {}, async waitForSelector() {}, async getAttribute() { return "live"; } };
    const result = redirects(browser, () => false, shared, "main", async () => 0, true, async () => 1, async () => "4px")
      .then(() => "resolved", (error) => error);
    await nextTurn();
    const wroteCheck = () => output.filter((line) => /^(ok|FAIL).*a part .*left in place/.test(line));
    if (fault !== "none") {
      assert.equal(wroteCheck().filter((line) => line.startsWith("ok")).length, 1);
      t.mock.timers.tick(fault === "rewritten route stalls" ? 5_000 : 30_000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      assert.equal(outcome?.message, "sector links with current marks: " + (fault === "rewritten route stalls" ? "install route timed out after 5000 ms" : "close context timed out after 30000 ms"));
    } else {
      assert.equal(await result, "resolved");
      assert.equal(wroteCheck().filter((line) => line.startsWith("ok")).length, 3);
    }
    assert.deepEqual(calls.slice(calls.indexOf("plain: open")), [
      "plain: open", "plain: close", "rewritten: open", "rewritten: route", "rewritten: unroute", "rewritten: close",
      ...(fault === "none" ? ["write: open", "write: route", "write: unroute", "write: close"] : []),
    ]);
  });
}

for (const fault of ["late installation", "stalled disposal", "failed initial navigation"]) {
  test("guarded navigation init script: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const late = Promise.withResolvers();
    const calls = [];
    const refused = new Error("initial navigation failed");
    const page = {
      async addInitScript() {
        calls.push("install");
        if (fault === "late installation") await late.promise;
        return { async dispose() {
          calls.push("dispose");
          if (fault === "stalled disposal") await new Promise(() => {});
        } };
      },
      async goto() {
        calls.push("navigate");
        if (fault === "failed initial navigation") throw refused;
      },
      async evaluate() { throw new Error("should not reach the observations"); },
    };
    const result = guardedNavigation(page).then(() => "resolved", (error) => error);
    await nextTurn();
    if (fault === "failed initial navigation") {
      assert.equal(await result, refused);
      assert.deepEqual(calls, ["install", "navigate", "dispose"]);
    } else {
      t.mock.timers.tick(5000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      const action = fault === "late installation" ? "install" : "remove";
      assert.equal(outcome?.message, `guarded navigation: ${action} init script timed out after 5000 ms`);
      late.resolve();
      await nextTurn();
      assert.deepEqual(calls, fault === "late installation" ? ["install", "dispose"] : ["install", "navigate", "dispose"]);
    }
  });
}

test("a stalled redirect-to-place route is removed before closing its context", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  t.mock.method(console, "log", () => {});
  const reads = [false, false, undefined, 1, true, 0, [["/news", "/"], 2]];
  const shared = {
    async addInitScript() { return { async dispose() {} }; },
    async goto() {}, async evaluate() { return reads.shift(); },
    on() {}, off() {}, async waitForRequest() {}, async hover() {}, async click() {}, async waitForFunction() {},
    async title() { return "Stocks | Watchlist"; }, url: () => new URL("/", base).href,
  };
  const cleanup = [];
  const browser = {
    async newContext() {
      return {
        async newPage() {
          let installed;
          return {
            on() {},
            async route(...args) { installed = args; await new Promise(() => {}); },
            async unroute(...args) { assert.deepEqual(args, installed); cleanup.push("unroute"); },
          };
        },
        async close() { cleanup.push("close"); },
      };
    },
  };
  const result = guardedNavigation(shared, browser, () => false).catch((error) => error);
  await nextTurn();
  t.mock.timers.tick(5000);
  const outcome = await Promise.race([result, nextTurn("pending")]);
  assert.equal(outcome?.message, "redirect to a place: install route timed out after 5000 ms");
  assert.deepEqual(cleanup, ["unroute", "close"]);
});

for (const fault of ["stalled init", "failed navigation", "stalled image reply", "cancelled image"]) {
  test("navigation before load: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const refused = new Error("initial navigation failed");
    const never = () => new Promise(() => {});
    let handler;
    let replying;
    let path;
    const page = {
      on() {},
      async route(match, respond) {
        [path, handler] = [match, respond];
        calls.push("install route");
      },
      async unroute(match, respond) {
        assert.equal(match, path);
        assert.equal(respond, handler);
        calls.push("remove route");
      },
      async addInitScript() {
        calls.push("install init script");
        if (fault === "stalled init") await never();
      },
      async goto() {
        calls.push("navigate");
        replying = handler({ async fulfill() {
          calls.push("release image");
          if (fault === "stalled image reply") await never();
          // The browser may have aborted this request by the time it reaches News.
          throw new Error("image cancelled");
        }, async abort() { calls.push("abort image"); } });
        if (fault === "failed navigation") throw refused;
      },
      async waitForFunction() {},
      async evaluate() { return { path: "/news", load: true, title: "News | Watchlist" }; },
      async close() { calls.push("close"); },
    };
    const browser = {
      async newPage() { return page; },
      async newContext() { return { newPage: browser.newPage, close: page.close }; },
    };
    const result = earlyNavigation(browser).then(() => "resolved", (error) => error);
    if (fault === "stalled init" || fault === "stalled image reply") {
      await nextTurn();
      assert.equal(output.some((line) => line.startsWith("ok")), false);
      t.mock.timers.tick(5000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      const step = fault === "stalled init" ? "install init script" : "settle held image";
      assert.equal(outcome?.message, `navigation before load: ${step} timed out after 5000 ms`);
    } else {
      assert.equal(await result, fault === "failed navigation" ? refused : "resolved");
      assert.equal(await Promise.race([replying.then(() => "handled"), nextTurn("pending")]), "handled");
    }
    assert.deepEqual(calls, [
      "install route", "install init script", ...(fault === "stalled init" ? [] : ["navigate"]),
      ...(fault === "stalled image reply" ? ["release image", "remove route", "abort image"] :
        fault === "cancelled image" ? ["release image", "remove route"] :
        fault === "failed navigation" ? ["remove route", "release image"] : ["remove route"]),
      "close",
    ]);
    assert.equal(output.filter((line) => line.startsWith("ok")).length, fault === "cancelled image" ? 1 : 0);
  });
}

for (const [entry, name, fault] of [
  [currentLinks, "current link row", "install init script"],
  [currentLinks, "current link row", "close context"],
  [currentLinks, "redrawn navigation row", "install route"],
  [currentLinks, "redrawn navigation row", "remove route"],
  [fragmentTargets, "fragment targets", "install route"],
  [fragmentTargets, "fragment targets", "install init script"],
  [fragmentTargets, "fragment targets", "remove route"],
  [fragmentTargets, "fragment targets", "close context"],
]) {
  test(name + ": stalled " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    t.mock.method(console, "log", () => {});
    let opens = 0;
    const browser = {
      async newContext({ viewport }) {
        assert.deepEqual(viewport, entry === currentLinks ? { width: 800, height: 400 } : { width: 360, height: 200 });
        const current = ++opens;
        const act = async (step) => {
          calls.push(step);
          if (step === fault) await new Promise(() => {});
        };
        const context = {
          async close() { await act("close context"); calls.push("closed"); },
          async newPage() {
            let installed;
            return {
              context: () => context,
              close: context.close,
              async route(...args) { installed = args; await act("install route"); },
              async unroute(...args) { assert.deepEqual(args, installed); await act("remove route"); },
              async addInitScript() { await act("install init script"); },
              async goto() {},
              async waitForFunction() {},
              async evaluate() {
                if (entry === fragmentTargets) return false; // Also exercise cleanup on a skip.
                return { href: "/news", scrolled: 1, inside: true, sideways: true, target: true };
              },
            };
          },
        };
        assert.ok(current <= 2);
        return context;
      },
      async newPage(options) { return (await this.newContext(options)).newPage(); },
    };
    const result = entry(browser, true).then(() => "passed", (error) => error);
    await nextTurn();
    const ms = fault === "close context" ? 30_000 : 5000;
    t.mock.timers.tick(ms - 1);
    assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
    t.mock.timers.tick(1);
    const outcome = await Promise.race([result, nextTurn("pending")]);
    assert.equal(outcome?.message, name + ": " + fault + " timed out after " + ms + " ms");
    if (calls.includes("install route")) assert.ok(calls.indexOf("remove route") > calls.indexOf("install route"));
    assert.equal(calls.at(-1), fault === "close context" ? "close context" : "closed");
    assert.equal(calls.filter((call) => call === "closed").length, opens - Number(fault === "close context"));
  });
}

for (const stall of ["fulfill matched route", "navigate to fragment"]) {
  test("fragment targets: stalled " + stall, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const cleanup = [];
    const never = new Promise(() => {});
    let respond;
    let reads = 0;
    const page = {
      async route(_, handler) { respond = handler; },
      async unroute(_, handler) { assert.equal(handler, respond); cleanup.push("unroute"); },
      async addInitScript() {},
      async goto() {},
      async evaluate() {
        if (++reads < 3) return true;
        if (stall === "fulfill matched route") void respond({
          request: () => ({ headers: () => ({}), method: () => "GET" }),
          fetch: async () => ({ headers: () => ({}), text: async () => "", status: () => 200 }),
          fulfill: () => never,
          async abort() { cleanup.push("abort"); },
        });
        return never;
      },
    };
    const result = fragmentTargets({ newContext: async () => ({
      newPage: async () => page, async close() { cleanup.push("close"); },
    }) }).catch((error) => error);
    await nextTurn();
    t.mock.timers.tick(stall === "fulfill matched route" ? 5000 : 30_000);
    const outcome = await Promise.race([result, nextTurn("pending")]);
    assert.match(String(outcome), new RegExp("fragment targets: " + stall + ".*timed out"));
    assert.deepEqual(cleanup, [...(stall === "fulfill matched route" ? ["abort"] : []), "unroute", "close"]);
  });
}

test("the fragment focus gate clears its deadline on arrival", async (t) => {
  const { fragmentReached } = await import("./navigation.mjs");
  const start = t.mock.method(globalThis, "setTimeout");
  const cancel = t.mock.method(globalThis, "clearTimeout");
  assert.equal(await fragmentReached(Promise.resolve(true)), true);
  assert.equal(start.mock.callCount(), 1);
  assert.equal(cancel.mock.calls[0].arguments[0], start.mock.calls[0].result);
});
