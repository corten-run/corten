import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { busyForms } from "./busy.mjs";

const never = () => new Promise(() => {});

for (const stalled of ["install", "remove"]) test(`busy read: stalled route ${stalled} stays inside its case`, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const diagnostics = [];
  t.mock.method(console, "error", (...args) => diagnostics.push(args));
  const route = "**/busy-read*";
  const calls = [];
  let handler;
  const page = {
    route(match, handle) {
      assert.equal(match, route);
      handler = handle;
      calls.push("install");
      return stalled === "install" ? never() : Promise.resolve();
    },
    unroute(match, handle) {
      assert.equal(match, route);
      assert.equal(handle, handler);
      assert.equal(typeof handle, "function");
      calls.push("remove");
      return stalled === "remove" ? never() : Promise.resolve();
    },
    evaluate() {
      calls.push("evaluate");
      if (stalled === "remove" && calls.length === 2) throw new Error("primary fixture setup failed");
      return Promise.resolve();
    },
    async close() { calls.push("closed shared page"); },
  };
  const result = busyForms(page, async () => []).then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.deepEqual(calls, stalled === "install" ? ["install"] : ["install", "evaluate", "remove"]);
  t.mock.timers.tick(5000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]),
    stalled === "install" ? "busy read: install route timed out after 5000 ms" : "primary fixture setup failed");
  assert.deepEqual(calls, stalled === "install" ? ["install", "remove", "evaluate"] : ["install", "evaluate", "remove", "evaluate"]);
  assert.equal(diagnostics.length, stalled === "remove" ? 1 : 0);
  if (stalled === "remove") assert.match(diagnostics[0][1].message, /busy read: remove route timed out after 5000 ms/);
});

test("busy read cannot pass on cleared marks without observing B's answer", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const reported = [];
  t.mock.method(console, "log", (line) => reported.push(line));
  const routes = new Map();
  const calls = [];
  const reads = [undefined, "true,true,-", "true,-,true", never(), "-,-,-", false];
  const page = {
    route(match, handler) {
      calls.push(`install ${match}`);
      routes.set(match, handler);
      return match === "**/busy-write*" ? never() : Promise.resolve();
    },
    async unroute(match, handler) {
      assert.equal(handler, routes.get(match));
      calls.push(`remove ${match}`);
      routes.delete(match);
    },
    async evaluate() { return reads.shift(); },
  };
  const result = busyForms(page, async () => []).then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.deepEqual(calls, ["install **/busy-read*"]);
  t.mock.timers.tick(5000);
  await nextTurn();
  assert.deepEqual(calls, ["install **/busy-read*", "remove **/busy-read*", "install **/busy-write*"]);
  assert.ok(reported.some((line) => line.startsWith("FAIL ") && line.includes("B's answer was not drawn")));
  t.mock.timers.tick(5000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "busy write: install route timed out after 5000 ms");
  assert.equal(calls.at(-1), "remove **/busy-write*");
  assert.equal(routes.size, 0);
});

for (const outcome of ["hangs", "rejects"]) test(`a busy read cannot hand off the shared page when delivering its response ${outcome}`, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const reported = [];
  const calls = [];
  t.mock.method(console, "log", (line) => reported.push(line));
  let read;
  const reads = [undefined, "true,true,-", "true,-,true", true, "-,-,-", false];
  const page = {
    route(match, handler) {
      calls.push(`install ${match}`);
      if (match === "**/busy-read*") read = handler;
      return match === "**/busy-write*" ? never() : Promise.resolve();
    },
    async unroute(match, handler) {
      assert.equal(handler, read);
      calls.push(`remove ${match}`);
    },
    async evaluate(fn, arg) {
      if (Array.isArray(arg) && arg[0] === "busy-a") void read({
        request: () => ({ url: () => "http://watch.test/busy-read?by=a" }),
        fulfill: () => {
          calls.push("fulfill A");
          return outcome === "hangs" ? never() : Promise.reject(new Error("driver rejected the response"));
        },
        async abort() { calls.push("abort A"); },
      });
      return reads.shift();
    },
    async close() { calls.push("closed shared page"); },
  };
  const result = busyForms(page, async () => []).then(() => "resolved", (error) => error.message);
  await nextTurn();
  if (outcome === "hangs") {
    assert.deepEqual(calls, ["install **/busy-read*", "fulfill A", "remove **/busy-read*"]);
    t.mock.timers.tick(5000);
  }
  assert.ok(!reported.some((line) => line.startsWith("ok  ")));
  assert.equal(await Promise.race([result, nextTurn("still pending")]), outcome === "hangs"
    ? "busy read: deliver the response timed out after 5000 ms"
    : "busy read: deliver the response failed");
  assert.deepEqual(calls.toSorted(), ["install **/busy-read*", "fulfill A", "remove **/busy-read*", "abort A"].toSorted());
  assert.ok(reported.some((line) => line.startsWith("FAIL ") && line.includes("deliver the response")));
});
