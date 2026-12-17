import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { failedAlertsRead } from "./page-refresh.mjs";

for (const fault of ["registration stalls", "navigation fails", "reply stalls", "unroute stalls", "late console error", "none"]) {
  test("the failed Alerts read releases its own fixture: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const refused = new Error("Alerts navigation refused");
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const other = () => {};
    const routes = new Set([other]);
    const reads = [];
    const errors = ["from another case"];
    const calls = [];
    const page = {
      async route(match, handler) {
        assert.equal(match, "**/alerts?saved=*");
        routes.add(handler);
        if (fault === "registration stalls") await new Promise(() => {});
      },
      async unroute(match, handler) {
        assert.equal(match, "**/alerts?saved=*");
        assert.notEqual(handler, other);
        assert.equal(routes.delete(handler), true);
        calls.push("unroute");
        if (fault === "late console error") errors.push("unrelated exception");
        if (fault === "unroute stalls") await new Promise(() => {});
      },
      async goto() { if (fault === "navigation fails") throw refused; },
      async waitForTimeout() {},
    };
    const result = failedAlertsRead(page, errors, reads, async () => {
      reads.push("GET /alerts?saved=1");
      await [...routes].at(-1)({
        request: () => ({ headers: () => ({ corten: "action" }) }),
        async abort() { calls.push("abort"); },
        async fulfill({ status }) {
          assert.equal(status, 502);
          calls.push("502");
          if (fault === "reply stalls") await new Promise(() => {});
          errors.push("502 Bad gateway");
        },
      });
    }, async () => "Saving...").then(() => "resolved", (error) => error);
    if (fault.endsWith("stalls")) {
      await nextTurn();
      assert.equal(output.some((line) => line.startsWith("ok")), false);
      t.mock.timers.tick(5000);
      const step = fault === "registration stalls" ? "install route" : fault === "reply stalls" ? "fulfill the 502" : "remove route";
      const outcome = await Promise.race([result, nextTurn("pending")]);
      assert.ok(outcome?.message.startsWith(`failed alerts read: ${step}`));
      assert.ok(outcome.message.endsWith(" timed out after 5000 ms"));
    } else {
      assert.equal(await result, fault === "navigation fails" ? refused : "resolved");
    }
    assert.deepEqual([...routes], [other]);
    assert.deepEqual(calls, fault === "reply stalls" ? ["502", "abort", "unroute"]
      : fault === "none" || fault === "late console error" || fault === "unroute stalls" ? ["502", "unroute"] : ["unroute"]);
    if (fault === "late console error") assert.match(output[0], /^FAIL .*unrelated exception/);
    assert.deepEqual(errors, ["from another case"]);
    assert.equal(output.some((line) => line.startsWith("ok")), fault === "none");
  });
}
