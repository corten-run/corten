import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { viewHelpers } from "./views.mjs";

const never = () => new Promise(() => {});
const responses = [
  { adopted: true, copied: true, follows: true, refused: 5, rejectsHiddenCollision: true },
  { removed: "a,c;c,a;true/false;c", viewed: "true" },
  true,
];

for (const mode of ["install", "evaluate", "unroute", "walk", "close", "success"]) test(`views smoke: ${mode}`, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const logs = [];
  t.mock.method(console, "log", line => logs.push(line));
  const calls = [];
  const original = new Error("shared evaluation failed");
  const url = "http://watch.test/";
  let sharedEvaluations = 0;
  const routes = label => {
    let handler;
    return {
      route(match, installed) {
        assert.equal(match, "**/smoke-views.js");
        handler = installed;
        calls.push(`install ${label}`);
        return mode === "install" && label === "shared" ? never() : Promise.resolve();
      },
      async unroute(match, removing) {
        assert.equal(match, "**/smoke-views.js");
        assert.equal(removing, handler);
        calls.push(`remove ${label}`);
        if (mode === "unroute" && label === "shared") await never();
      },
    };
  };
  const shared = {
    ...routes("shared"),
    url: () => url,
    async close() { assert.fail("the shared page does not belong to this case"); },
    async evaluate() {
      calls.push("evaluate shared");
      if (mode === "evaluate") throw original;
      return responses[sharedEvaluations++];
    },
  };
  const walk = {
    ...routes("walk"),
    async goto(address) { assert.equal(address, url); calls.push("goto walk"); },
    async evaluate() {
      calls.push("evaluate walk");
      return mode === "walk" ? never() : "true;true;b,a,c;a,b,c;true";
    },
    async close() { return context.close(); },
  };
  const context = {
    async newPage() { calls.push("open owned page"); return walk; },
    async close() {
      calls.push("close owned context");
      if (mode === "close") await never();
      calls.push("closed owned context");
    },
  };
  const browser = { async newContext() { return context; }, async newPage() { return walk; } };
  let rejection;
  const result = viewHelpers(shared, browser).then(() => "resolved", error => {
    rejection = error;
    return error.message;
  });
  await nextTurn();
  const timeout = {
    install: ["views module: install route", 5000],
    unroute: ["views module: remove route", 5000],
    walk: ["views row walk: read rows", 5000],
    close: ["views row walk: close context", 30_000],
  }[mode];
  if (timeout) {
    const [step, ms] = timeout;
    assert.equal(await Promise.race([result, nextTurn("pending")]), "pending");
    assert.ok(!logs.some(line => line.startsWith("ok  ") && line.includes("finds a form row")));
    t.mock.timers.tick(ms);
    assert.equal(await Promise.race([result, nextTurn("pending")]), `${step} timed out after ${ms} ms`);
  } else if (mode === "evaluate") {
    assert.equal(await result, original.message);
    assert.equal(rejection, original);
  } else assert.equal(await result, "resolved");
  const privateCase = !["install", "evaluate", "unroute"].includes(mode);
  assert.deepEqual(calls, [
    "install shared",
    ...Array(mode === "install" ? 0 : mode === "evaluate" ? 1 : 3).fill("evaluate shared"),
    "remove shared",
    ...(privateCase ? ["open owned page", "install walk", "goto walk", "evaluate walk", "remove walk", "close owned context"] : []),
    ...(privateCase && mode !== "close" ? ["closed owned context"] : []),
  ]);
  const rowVerdict = logs.find(line => line.includes("finds a form row from inside it"));
  if (mode === "close") assert.match(rowVerdict, /^FAIL .*close context timed out/);
  else if (mode === "success") assert.match(rowVerdict, /^ok /);
  else assert.equal(rowVerdict, undefined);
  const sharedVerdict = logs.find(line => line.includes("view adopts SSR"));
  if (mode === "unroute") assert.match(sharedVerdict, /^FAIL .*remove route timed out/);
});
