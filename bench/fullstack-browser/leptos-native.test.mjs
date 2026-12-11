import assert from "node:assert/strict";
import childProcess from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { cellReader } from "./cell-records.mjs";
import { openEvidence } from "./native-evidence.mjs";
import { leptosWriteEndpoint } from "./navigation.mjs";
import { OwnedDocker, run } from "./run.mjs";
import { validateSaved } from "./verify.mjs";

test("the real hydrated Leptos writes pass capture and saved replay", {
  skip: process.env.CORTEN_NATIVE_LEPTOS !== "1" && "requires opt-in production Leptos Docker build and Chromium",
  timeout: 20 * 60_000,
}, async (t) => {
  const scratch = mkdtempSync(join(tmpdir(), "corten-leptos-native-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const cases = ["fixture-en-US-desktop-js", "api-fr-FR-mobile-js"];
  const folder = join(scratch, "leptos-proof");
  const summary = await run(["w1", "--build", "--out", folder, "--apps", "leptos", "--cases", cases.join(",")]);
  assert.equal(summary.code.dirty, false);
  assert.equal(summary.builds.leptos?.passed, true, "Native Leptos image did not build");
  assert.deepEqual(summary.cleanupFailures, []);
  const saved = await validateSaved({ folder, round: "w1", commit: summary.code.commit });
  assert.deepEqual(saved.invalid, []);
  assert.equal(saved.intrinsic.valid, true);
  assert.equal(saved.selectedComplete, true);
  assert.equal(saved.cleanupComplete, true);
  assert.equal(saved.qualificationPassed, false);
  assert.deepEqual(saved.cells.filter((c) => c.selected).map((c) => [c.app, c.case, c.disposition]).sort(),
    cases.map((key) => ["leptos", key, "qualified"]).sort());
  const read = cellReader(summary, openEvidence(folder));
  for (const key of cases) {
    const cell = summary.cells.leptos.find((c) => c.case === key);
    const e = read(cell, "leptos").evidence;
    assert.equal(e.nativeCleanup?.outcome, "observed", `Native Leptos Home cleanup failed for ${key}`);
    assert.equal(e.functionalChecksPassed, true, `Native Leptos functional checks failed for ${key}: ${JSON.stringify(e.failures)}`);
    assert.deepEqual(e.mutationProbes.attempts.slice(3).map(({ kind, path, status }) => [kind, path, status]), [
      ["leptos-action-cross-site-origin", "/api/marketplace-alert", 403],
      ["leptos-action-cross-site-fetch-metadata", "/api/marketplace-alert", 403],
    ]);
    assert.deepEqual(e.mutationProbes.failures, []);
    const rows = e.steps.filter((r) => r.action.input);
    assert.deepEqual(rows.map((r) => r.action.kind), ["accepted-write", "invalid-email", "invalid-price"]);
    for (const row of rows) {
      const posts = row.requests.filter((r) => r.method === "POST");
      assert.equal(posts.length, 1);
      assert.equal(row.leptosSubmit?.formNode, row.formBefore.enhancement?.formNode);
      assert.equal(leptosWriteEndpoint(row, posts[0], row.action, e), "/api/marketplace-alert");
      // The following readback uses Playwright's request context, not the page.
      const [dom, after] = [row.resourcesAtDOM, row.resources];
      assert.equal(dom.scope, after.scope);
      const listeners = (sample) => sample.scopes.find((entry) => entry.scope === sample.scope).owned.listeners;
      assert.equal(listeners(dom), listeners(after), "The harness submit listener reached the app's DOM resource count");
      assert.equal(dom.unattributed.listeners, after.unattributed.listeners, "The harness submit listener reached the unattributed DOM resource count");
    }
    for (const kind of ["glue", "wasm"])
      assert.ok(e.platformLifecycle.events.some((r) => r.event === "leptos-asset-script" && r.kind === kind && r.code?.bytes > 0),
        `No parsed ${kind} bytes observed for ${key}`);
  }
});

test("an unconfirmed context close stops the native run before starting its next case", {
  skip: process.env.CORTEN_NATIVE_LEPTOS !== "1" && "requires opt-in production Leptos Docker build and Chromium",
  timeout: 20 * 60_000,
}, async (t) => {
  for (const fault of ["application", "application and inspect", "parser"]) await t.test(fault, (t) => closeRefusal(t, fault));
});

async function closeRefusal(t, fault) {
  const { chromium } = await import("@playwright/test");
  const launch = chromium.launch.bind(chromium);
  let faultCount = 0, contextCount = 0, inspectAfterCase = false, inspectRefused = false;
  if (fault === "application and inspect") {
    const record = OwnedDocker.prototype.record;
    t.mock.method(OwnedDocker.prototype, "record", function (event) {
      const result = record.call(this, event);
      if (event.event === "browser-window") inspectAfterCase = true;
      return result;
    });
    const spawn = childProcess.spawn;
    const replace = t.mock.method(childProcess, "spawn", (binary, args, options) => {
      if (binary === "docker" && args[0] === "inspect" && inspectAfterCase && !inspectRefused) {
        inspectRefused = true;
        return spawn(process.execPath, ["--eval", "process.exitCode=1"], options);
      }
      return spawn(binary, args, options);
    });
    syncBuiltinESMExports();
    t.after(() => { replace.mock.restore(); syncBuiltinESMExports(); });
  }
  t.mock.method(chromium, "launch", async (...args) => {
    const browser = await launch(...args), create = browser.newContext.bind(browser);
    t.mock.method(browser, "newContext", async (...args) => {
      const context = await create(...args);
      if (++contextCount === (fault === "parser" ? 2 : 1)) t.mock.method(context, "close", async () => {
        faultCount++; throw new Error("Injected context close refusal");
      });
      return context;
    });
    return browser;
  });
  const scratch = mkdtempSync(join(tmpdir(), "corten-leptos-close-refusal-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const cases = ["fixture-en-US-desktop-js", "api-fr-FR-mobile-js"];
  const folder = join(scratch, "leptos-close-refusal");
  const summary = await run(["w1", "--build", "--out", folder, "--apps", "leptos", "--cases", cases.join(",")]);
  assert.equal(summary.builds.leptos?.passed, true, JSON.stringify(summary.failures));
  assert.equal(faultCount, 1);
  assert.equal(inspectRefused, fault === "application and inspect");
  assert.equal(summary.qualificationPassed, false);
  assert.equal(summary.complete, false);
  assert.deepEqual(summary.failures, ["Browser context closure unconfirmed; refusing another case"]);
  assert.equal(summary.native.browserTerminal?.connectedAfter, false);
  const [attempted, stopped] = summary.cells.leptos.filter((c) => cases.includes(c.case));
  const role = fault === "parser" ? "ssr-parser" : "application";
  const unclosed = summary.native.contexts.filter((r) => r.role === role && r.absentAfter !== true);
  assert.equal(unclosed.length, 1);
  assert.deepEqual(summary.native.browserTerminal.contextsBefore, [unclosed[0].id]);
  if (inspectRefused) {
    assert.equal(attempted.evidence, null);
    assert.match(attempted.reason, /^docker inspect: exit 1/);
  } else {
    const read = cellReader(summary, openEvidence(folder));
    assert.equal(read(attempted, "leptos").evidence.cleanup.contextClosed, fault === "parser");
  }
  assert.equal(attempted.outcome, "failed");
  assert.equal(stopped.outcome, "not-run");
}

test("a lost native Leptos submit reply remains a failed cell through sealed v2 replay", {
  skip: process.env.CORTEN_NATIVE_LEPTOS !== "1" && "requires opt-in production Leptos Docker build and Chromium",
  timeout: 20 * 60_000,
}, async (t) => {
  const { chromium } = await import("@playwright/test");
  const launch = chromium.launch.bind(chromium);
  let lost = 0;
  t.mock.method(chromium, "launch", async (...args) => {
    const browser = await launch(...args), create = browser.newContext.bind(browser);
    t.mock.method(browser, "newContext", async (...args) => {
      const context = await create(...args), attach = context.newCDPSession.bind(context);
      t.mock.method(context, "newCDPSession", async (...args) => {
        const session = await attach(...args), send = session.send.bind(session);
        let submit = false;
        t.mock.method(session, "send", async (method, params) => {
          if (method === "Page.createIsolatedWorld" && params.worldName === "corten-leptos-submit") submit = true;
          const reply = await send(method, params);
          if (submit && method === "Runtime.evaluate") { lost++; throw new Error("Injected lost arm reply"); }
          return reply;
        });
        return session;
      });
      return context;
    });
    return browser;
  });
  const scratch = mkdtempSync(join(tmpdir(), "corten-leptos-submit-refusal-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const key = "fixture-en-US-desktop-js", folder = join(scratch, "leptos-submit-refusal");
  const summary = await run(["w1", "--build", "--out", folder, "--apps", "leptos", "--cases", key]);
  assert.equal(lost, 1);
  assert.deepEqual(summary.failures, []);
  const read = cellReader(summary, openEvidence(folder));
  const cell = read(summary.cells.leptos.find((c) => c.case === key), "leptos");
  assert.equal(cell.outcome, "failed");
  assert.equal(cell.evidence.cleanup.contextClosed, true);
  const row = cell.evidence.steps.at(-1);
  assert.deepEqual(row.failures, ["Leptos submit observer teardown unconfirmed"]);
  assert.equal(row.dom, null); assert.equal(row.readback, null);
  const saved = await validateSaved({ folder, round: "w1", commit: summary.code.commit });
  assert.deepEqual(saved.invalid, []);
  assert.equal(saved.intrinsic.valid, true);
  assert.equal(saved.status, "blocked");
  assert.equal(saved.qualificationPassed, false);
  assert.equal(saved.cells.find((c) => c.app === "leptos" && c.case === key).outcome, "failed");
});
