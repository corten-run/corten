import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { namedFormNavigation, generatedFormViews, formSubmission } from "./forms.mjs";
import { liveRegionControls } from "./live-streams.mjs";
import { appendPatches } from "./patches.mjs";
import { prefetch, navAlso, navAmp, navFar, navNul, navTies } from "./prefetch.mjs";
import { screenRead } from "./screen-read.mjs";
import { secondRuntime } from "./second-runtime.mjs";
import { styles } from "./styles.mjs";
import { queuedPage } from "./submit-queue.mjs";
import { svgNavigation } from "./svg-nav.mjs";
import { trustedTypes } from "./trusted-types.mjs";
import { idleFeedDisconnect } from "./feeds.mjs";

const dataSaver = (browser) => prefetch(false, {}, [], browser, [], null, "no swaps");
const policy = (browser) => trustedTypes({ request: { get: async () => ({ headers: () => ({}) }) } }, browser);
const svg = (browser) => svgNavigation(browser, () => {}, "");
const never = new Promise(() => {});

for (const run of [namedFormNavigation, generatedFormViews, formSubmission, liveRegionControls, appendPatches,
  dataSaver, navAlso, navAmp, navFar, navNul, navTies, screenRead, secondRuntime, styles, queuedPage, svg, policy, idleFeedDisconnect]) {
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
