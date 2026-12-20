import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { base } from "./helpers.mjs";
import { backToLink, history, typedThrough } from "./history.mjs";

for (const stall of ["go back", "Tab after Back"]) {
  test(`Back to a link: a stalled ${stall} stops the case and closes its context`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    const act = async (what) => {
      calls.push(what);
      if (what === stall) await new Promise(() => {});
    };
    const context = {
      async newPage() {
        const caseCalls = [];
        return {
          context: () => context,
          async route() {}, async unroute() {}, async goto() {}, async $eval() {}, async waitForFunction() {},
          async evaluate(fn) {
            calls.push("read");
            const source = String(fn);
            if (source.includes("traverseGeometry")) {
              const settled = { focused: true, inView: true, left: 10, right: 20, scroll: 1, current: "page" };
              return { finished: settled, after: settled };
            }
            if (source.includes("smokeFrames.run")) return { view: { focused: false, inView: false, scroll: 0 }, ended: { how: "AbortError" } };
            if (source.includes("smokeEnded")) return { how: "finished", view: { focused: true, inView: true, scroll: 1 } };
            if (source.includes('scroll === "bottom"')) return 100;
            return {};
          },
          keyboard: { press: (key) => {
            const next = key === "Tab" && caseCalls.includes("go back") ? "Tab after Back" : key;
            return act(next);
          } },
          goBack: () => {
            caseCalls.push("go back");
            return act("go back");
          },
        };
      },
      close: () => act("close"),
    };
    const browser = { async newContext() { return context; } };
    const result = backToLink(true, browser, "").catch((error) => error);
    await nextTurn();
    t.mock.timers.tick(5000);
    const error = await Promise.race([result, nextTurn("pending")]);
    assert.ok(error.message?.endsWith(`: ${stall} timed out after 5000 ms`), String(error));
    assert.deepEqual(calls.slice(-2), [stall, "close"]);
  });
}

const name = "history test";
for (const mode of ["stalled route", "stalled removal", "failed navigation", "missing Alerts", "stalled close", "clean close"]) {
  test(`history form fixture: ${mode}`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    const fault = new Error(mode);
    const never = () => new Promise(() => {});
    let match;
    let handler;
    const page = {
      async route(pattern, respond) {
        calls.push("install route");
        match = pattern;
        handler = respond;
        if (mode === "stalled route") await never();
      },
      async unroute(pattern, respond) {
        assert.equal(pattern, match);
        assert.equal(respond, handler);
        calls.push("remove route");
        if (mode === "stalled removal") await never();
      },
      async goto() {
        calls.push("navigate");
        if (mode === "failed navigation") throw fault;
      },
      async selectOption() { calls.push("select stock"); },
      async fill() { calls.push("fill price"); },
      async goBack() { calls.push("Back"); },
      async waitForFunction() {
        calls.push("await Alerts");
        if (mode === "missing Alerts") throw fault;
      },
      async inputValue(selector) {
        calls.push("read value");
        return selector.endsWith("select") ? "SOLR" : "123.45";
      },
      context: () => context,
    };
    const context = {
      async newPage() { return page; },
      async close() {
        calls.push("close context");
        if (mode === "stalled close") await never();
        calls.push("closed context");
      },
    };
    const browser = { async newContext() { return context; } };
    const result = typedThrough(browser, name, async () => {}, async () => { calls.push("leave Alerts"); }, 2)
      .then((read) => ({ read }), (error) => ({ error }));
    await nextTurn();
    if (mode.startsWith("stalled")) {
      assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
      t.mock.timers.tick(mode === "stalled close" ? 30_000 : 5_000);
      const settled = await Promise.race([result, nextTurn("pending")]);
      const step = mode === "stalled close" ? "close context timed out after 30000 ms"
        : `${mode === "stalled route" ? "install" : "remove"} route timed out after 5000 ms`;
      assert.equal(settled.error?.message, `${name}: ${step}`);
      assert.equal(calls.includes("closed context"), mode !== "stalled close");
    } else if (mode === "clean close") {
      assert.deepEqual(await result, { read: { id: "SOLR", above: "123.45" } });
      assert.deepEqual(calls, ["install route", "navigate", "select stock", "fill price", "leave Alerts",
        "Back", "Back", "await Alerts", "read value", "read value", "remove route", "close context", "closed context"]);
      assert.equal(match(new URL("/news", base)), true);
      assert.equal(match(new URL("/news?r=2", base)), false);
    } else {
      const settled = await result;
      assert.equal(settled.error, fault);
      assert.deepEqual(calls.slice(-3), ["remove route", "close context", "closed context"]);
      assert.equal(calls.includes("read value"), false);
    }
  });
}

for (const [name, fault] of [
  ["history typed fields", "close context"],
  ["history autocomplete off", "Alerts not ready"],
  ["history autocomplete off", "install route"],
  ["history autocomplete off", "remove route"],
  ["history file field", "install init script"],
  ["history shadowed form", "keyboard.type"],
]) {
  test(name + ": stalled " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    const calls = [];
    let opened = 0;
    let closed = 0;
    const browser = {
      browserType: () => ({ name: () => "firefox" }),
      async newContext() {
        const first = ++opened === 1; // The reinserted-field case precedes these fixtures.
        const act = async (step) => {
          if (first) return;
          calls.push(step);
          if (step === fault) await new Promise(() => {});
        };
        let installed;
        const context = {
          async close() { await act("close context"); closed++; },
          async newPage() {
            return {
              context: () => context,
              async route(...args) { installed = args; await act("install route"); },
              async unroute(...args) { assert.deepEqual(args, installed); await act("remove route"); },
              async addInitScript() { await act("install init script"); },
              async reload() {}, async setInputFiles() {}, async focus() {},
              keyboard: { async press() {}, type: () => act("keyboard.type") },
              on() {}, async goto() {}, async click() {}, async requestGC() {}, async check() {},
              async waitForFunction(fn) {
                if (fault === "Alerts not ready" && opened === 3 && fn.toString().includes("#alert-form")) throw new Error(fault);
              }, async waitForSelector() {}, async goBack() {}, async goForward() {},
              async inputValue() { if (opened === 3) calls.push("read fields"); }, async selectOption() {}, async fill() {}, async evaluate() { return {}; },
            };
          },
        };
        return context;
      },
    };
    const result = history(true, browser, "", []).catch((error) => error);
    await nextTurn();
    const ms = fault === "close context" || fault === "keyboard.type" ? 30_000 : 5000;
    t.mock.timers.tick(ms);
    const outcome = await Promise.race([result, nextTurn("pending")]);
    if (fault === "Alerts not ready") {
      assert.equal(outcome?.message, fault);
      assert.ok(!calls.includes("read fields"));
    } else assert.equal(outcome?.message, name + ": " + fault + " timed out after " + ms + " ms");
    assert.equal(closed, opened - Number(fault === "close context"));
    assert.equal(calls.at(-1), "close context");
    if (fault !== "close context") assert.equal(calls.at(-2), "remove route");
  });
}
