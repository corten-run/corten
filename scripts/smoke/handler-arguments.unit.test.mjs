import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { handlerArguments, opaqueHandlerScope } from "./handler-arguments.mjs";

for (const mode of ["stalled page", "failed navigation", "stalled close", "clean close"]) {
  test("handler arguments: " + mode, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const calls = [];
    const logs = [];
    t.mock.method(console, "log", (line) => logs.push(line));
    const failed = new Error("quoted fixture navigation rejected");
    const nextFixture = new Error("next fixture is outside this control");
    const never = () => new Promise(() => {});
    const text = "It's \"<b>\" & more";
    const encoded = "It&#39;s \\\"&lt;b&gt;\\\" &amp; more";
    const served = "data-on='connect:quoted.show($t,\"" + encoded + "\",[\"" + encoded + "\"],=said,=held)'"
      + " <li data-ref=\"said\" data-ref-value='\"" + encoded + "\"'>"
      + " <li data-ref=\"held\" data-ref-value='true'>";
    const page = {
      async goto() {
        calls.push("navigate");
        if (mode === "failed navigation") throw failed;
      },
      async waitForFunction() {
        return { async jsonValue() { return JSON.stringify([text, [text], [text, "plain"], [true, false]]); } };
      },
      request: { async get() { return { async text() { return served; } }; } },
      async close() { return context.close(); },
    };
    const context = {
      async newPage() {
        calls.push("open page");
        return mode === "stalled page" ? never() : page;
      },
      async close() {
        calls.push("close context");
        if (mode === "stalled close") await never();
        calls.push("closed context");
      },
    };
    let opened = false;
    const browser = {
      async newContext() {
        calls.push("open context");
        if (opened) throw nextFixture;
        opened = true;
        return context;
      },
      async newPage() { return (await this.newContext()).newPage(); },
    };
    const result = handlerArguments(browser).then(() => "resolved", (error) => error);
    await nextTurn();
    if (mode === "stalled page" || mode === "stalled close") {
      assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
      assert.ok(!logs.some((line) => line.startsWith("ok")));
      t.mock.timers.tick(30_000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      const step = mode === "stalled page" ? "open page" : "close context";
      assert.equal(outcome?.message, "Quoted arguments: " + step + " timed out after 30000 ms");
      assert.deepEqual(calls, mode === "stalled page"
        ? ["open context", "open page", "close context", "closed context"]
        : ["open context", "open page", "navigate", "close context"]);
      assert.equal(logs.filter((line) => line.startsWith("FAIL")).length, mode === "stalled close" ? 2 : 0);
    } else if (mode === "failed navigation") {
      assert.equal(await result, failed);
      assert.deepEqual(calls, ["open context", "open page", "navigate", "close context", "closed context"]);
      assert.deepEqual(logs, []);
    } else {
      assert.equal(await result, nextFixture);
      assert.deepEqual(calls, ["open context", "open page", "navigate", "close context", "closed context", "open context"]);
      assert.equal(logs.filter((line) => line.startsWith("ok")).length, 2);
    }
  });
}

test("the shared handler scope closes its context when opening its page stalls", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let closed = false;
  const context = { newPage: () => new Promise(() => {}), async close() { closed = true; } };
  const browser = { async newContext() { return context; }, newPage: context.newPage };
  const result = opaqueHandlerScope(browser).catch((error) => error);
  await nextTurn();
  t.mock.timers.tick(30_000);
  const outcome = await Promise.race([result, nextTurn("pending")]);
  assert.equal(outcome?.message, "shared handler scope: open page timed out after 30000 ms");
  assert.equal(closed, true);
});

for (const [index, name] of ["Pushed arguments", "nested handler scope", "handler form controls"].entries()) {
  test(name + ": a stalled page closes its own context", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    const closed = [];
    let opened = 0;
    const browser = {
      async newContext() {
        const id = opened++;
        return {
          async newPage() {
            if (id === index + 1) await new Promise(() => {});
            return {
              async goto() {},
              async waitForFunction() { return { async jsonValue() { return "[]"; } }; },
              request: { async get() { return { async text() { return ""; } }; } },
              locator() {
                let presses = 0;
                return {
                  async textContent() { return String(presses); },
                  async click() { presses++; },
                  async getAttribute() {}, async elementHandle() {}, async evaluateAll() {},
                };
              },
            };
          },
          async close() { closed.push(id); },
        };
      },
    };
    const result = handlerArguments(browser).catch((error) => error);
    await nextTurn();
    t.mock.timers.tick(30_000);
    const outcome = await Promise.race([result, nextTurn("pending")]);
    assert.equal(outcome?.message, name + ": open page timed out after 30000 ms");
    assert.deepEqual(closed, Array.from({ length: index + 2 }, (_, i) => i));
  });
}
