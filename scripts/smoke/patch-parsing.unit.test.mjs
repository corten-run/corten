import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { patchParsing } from "./patch-parsing.mjs";

for (const mode of ["stalled page", "stalled content", "stalled evaluate", "failed assertion read", "stalled close", "success"]) {
  test(`HTML parsing fixture: ${mode}`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const logs = [];
    t.mock.method(console, "log", (line) => logs.push(line));
    const calls = [];
    const failure = new Error("parser assertion read failed");
    const never = () => new Promise(() => {});
    let contents = 0;
    let evaluations = 0;
    const page = {
      async setContent() {
        calls.push("set content");
        if (++contents === 2 && mode === "stalled content") await never();
      },
      async evaluate() {
        calls.push("evaluate");
        if (++evaluations === 2 && mode === "stalled evaluate") await never();
        if (mode === "failed assertion read") throw failure;
        return true;
      },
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
    const browser = { async newContext() { calls.push("open context"); return context; } };
    const result = patchParsing(browser).then(() => "resolved", (error) => error);
    await nextTurn();
    const timeout = mode === "stalled page" ? "open page" : mode === "stalled close" ? "close context" : undefined;
    const step = mode === "stalled content" ? "set content" : mode === "stalled evaluate" ? "read DOM" : undefined;
    if (timeout) {
      assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
      assert.ok(!logs.some(line => line.startsWith("ok ")));
      t.mock.timers.tick(30_000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      assert.equal(outcome?.message, `HTML parsing fixture: ${timeout} timed out after 30000 ms`);
    } else if (step) {
      assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
      t.mock.timers.tick(5_000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      assert.equal(outcome?.message, `HTML parsing fixture: ${step} for an <annotation-xml> with an HTML encoding holds HTML timed out after 5000 ms`);
      assert.deepEqual(calls.slice(-2), ["close context", "closed context"]);
      assert.equal(contents, 2);
      assert.equal(evaluations, mode === "stalled content" ? 1 : 2);
      assert.ok(!logs.some(line => line.startsWith("ok ")));
      assert.ok(logs.some(line => line.startsWith("FAIL ") && line.includes(outcome.message)));
    } else if (mode === "failed assertion read") {
      assert.equal(await result, failure);
    } else assert.equal(await result, "resolved");

    assert.deepEqual(calls.slice(0, 2), ["open context", "open page"]);
    if (mode === "stalled page") assert.deepEqual(calls.slice(2), ["close context", "closed context"]);
    else if (mode === "failed assertion read") assert.deepEqual(calls.slice(2), ["set content", "evaluate", "close context", "closed context"]);
    else assert.ok(calls.includes("evaluate"));
    if (mode === "stalled close") {
      assert.equal(calls.at(-1), "close context");
      assert.ok(logs.some(line => /^FAIL .*close context timed out/.test(line)));
    } else if (mode === "success") {
      assert.equal(calls.at(-1), "closed context");
      assert.ok(logs.some(line => line.startsWith("ok ")));
    }
  });
}
