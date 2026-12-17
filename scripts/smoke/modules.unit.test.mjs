import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { modules } from "./modules.mjs";

for (const mode of ["stalled route", "stalled removal", "rejected route", "stalled close", "clean close"]) {
  test(`module retry fixture: ${mode}`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    const logged = [];
    t.mock.method(console, "log", (line) => logged.push(line));
    const routeError = new Error("route setup rejected");
    const nextFixture = new Error("second fixture is outside this control");
    const never = () => new Promise(() => {});
    let handler;
    let matcher;
    const route = {
      request: () => ({ resourceType: () => "script" }),
      abort: async () => { calls.push("abort request"); },
      continue: async () => { calls.push("continue request"); },
    };
    const page = {
      on() {},
      async route(_match, respond) {
        calls.push("install route");
        matcher = _match;
        handler = respond;
        if (mode === "stalled route") await never();
        if (mode === "rejected route") throw routeError;
      },
      async unroute(match, respond) {
        assert.equal(match, matcher);
        assert.equal(respond, handler);
        calls.push("remove route");
        if (mode === "stalled removal") await never();
      },
      async goto() {
        calls.push("navigate");
        for (let i = 0; i < 3; i++) await handler(route);
      },
      async waitForSelector() {},
      async getAttribute() { return "live"; },
      async close() { return context.close(); },
    };
    const context = {
      async newPage() { return page; },
      async close() {
        calls.push("close context");
        if (mode === "stalled close") await never();
        calls.push("closed context");
      },
    };
    let opened = false;
    const browser = {
      async newContext() {
        if (opened) throw nextFixture;
        opened = true;
        return context;
      },
      async newPage() { return (await this.newContext()).newPage(); },
    };
    const result = modules(browser, "#live", null).then(() => "resolved", (error) => error);
    await nextTurn();
    const requests = ["navigate", "abort request", "abort request", "continue request"];
    if (mode.startsWith("stalled")) {
      assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
      assert.deepEqual(logged, []);
      const stalledSetup = mode === "stalled route";
      t.mock.timers.tick(mode === "stalled close" ? 30_000 : 5_000);
      const error = await Promise.race([result, nextTurn("pending")]);
      const step = mode === "stalled close" ? "close context timed out after 30000 ms"
        : `${stalledSetup ? "install" : "remove"} route timed out after 5000 ms`;
      assert.equal(error?.message, `dropped script module: ${step}`);
      assert.deepEqual(calls, ["install route", ...(stalledSetup ? [] : requests), "remove route", "close context",
        ...(mode === "stalled close" ? [] : ["closed context"])]);
      assert.deepEqual(logged, []);
    } else if (mode === "rejected route") {
      assert.equal(await result, routeError);
      assert.deepEqual(calls, ["install route", "remove route", "close context", "closed context"]);
      assert.deepEqual(logged, []);
    } else {
      assert.equal(await result, nextFixture);
      assert.deepEqual(calls, ["install route", ...requests, "remove route", "close context", "closed context"]);
      assert.equal(logged.length, 1);
      assert.match(logged[0], /^ok .*first two requests fail/);
    }
  });
}

for (const [index, name] of ["refused format module", "held field module", "refused field module"].entries()) {
  test(name + ": stalled route still removes the handler and closes the context", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    const cleanup = [];
    let count = 0;
    const browser = {
      async newContext() {
        const id = count++;
        return {
          async newPage() {
            return {
              on() {},
              async route() { if (id === index + 1) await new Promise(() => {}); },
              async unroute() { cleanup.push("remove " + id); },
              async goto() {},
              async waitForSelector() {},
              async getAttribute() { return "live"; },
              async evaluate() { return true; },
              async waitForRequest() {},
              async click() {},
              async waitForFunction() { return { async jsonValue() { return "select,air"; } }; },
              async selectOption() {},
            };
          },
          async close() { cleanup.push("close " + id); },
        };
      },
    };
    const result = modules(browser, "#live", null).catch((error) => error);
    await nextTurn();
    t.mock.timers.tick(5_000);
    const error = await Promise.race([result, nextTurn("pending")]);
    assert.equal(error?.message, name + ": install route timed out after 5000 ms");
    assert.deepEqual(cleanup.slice(-2), ["remove " + (index + 1), "close " + (index + 1)]);
  });
}
