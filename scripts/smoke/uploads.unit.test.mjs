import { errors as playwrightErrors } from "@playwright/test";
import { runInNewContext } from "node:vm";
import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { base } from "./helpers.mjs";
import { abandonedUploads, patchUploads, uploadReplies } from "./uploads.mjs";

for (const fault of ["replacement fails", "route removal stalls", "none"]) {
  test("upload patch removes just its own route: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const refused = new Error("could not choose a replacement file");
    const calls = [];
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const other = () => {};
    const routes = new Set([other]);
    const observedFiles = ["card.png", "card.png", "", "card.png 11", ""];
    let handler;
    let count = 0;
    let replying;
    const page = {
      async route(match, respond) {
        assert.equal(match, "**/upload-test");
        handler = respond;
        routes.add(respond);
      },
      async unroute(match, respond) {
        assert.equal(match, "**/upload-test");
        calls.push("remove route");
        if (respond) {
          assert.equal(respond, handler);
          routes.delete(respond);
        } else {
          routes.clear();
        }
        if (fault === "route removal stalls") await new Promise(() => {});
      },
      async setInputFiles() {},
      async click() {
        count++;
        if (count !== 3) return;
        replying = handler({ async fulfill({ status, body }) {
          assert.equal(status, 200);
          assert.equal(body, ' class="taken-other"');
          calls.push("release reply");
        } });
      },
      async waitForSelector() {},
      async getAttribute() { return "true"; },
      async evaluate(fn, value) {
        if (value === "another png" && fault === "replacement fails") throw refused;
        if (fn.toString().includes('?.remove()')) calls.push("remove form");
        if (fn.toString().includes("Array.from")) return observedFiles.shift();
      },
    };
    const result = patchUploads([], page, (extra) => extra).then(() => "resolved", (error) => error);
    await nextTurn();
    if (fault === "route removal stalls") {
      assert.equal(output.some((line) => line.startsWith("ok")), false);
      t.mock.timers.tick(5000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      assert.equal(outcome?.message, "patch upload: remove route timed out after 5000 ms");
    } else {
      assert.equal(await result, fault === "replacement fails" ? refused : "resolved");
    }
    assert.equal(await Promise.race([replying.then(() => "handled"), nextTurn("pending")]), "handled");
    assert.deepEqual(calls, ["release reply", "remove route", "remove form"]);
    assert.deepEqual([...routes], [other]);
    assert.equal(output.filter((line) => line.startsWith("ok")).length, fault === "none" ? 2 : 0);
  });
}

for (const fault of ["quiet wait stalls", "quiet browser timeout", "503 then 0", "restore stalls", "observer install stalls", "abort press fails", "redirect setup fails", "status unroute stalls", "status reply stalls", "none"]) {
  test("account upload replies clean up their own routes: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const refused = new Error("failed to exercise the upload");
    const other = () => {};
    const routes = new Set([other]);
    const sent = [];
    let loads = 0;
    let removed = 0;
    let restored = 0;
    const quietWaits = [];
    let matcher;
    let status;
    const form = new EventTarget();
    const window = {};
    const page = {
      async route(match, respond) {
        assert.equal(match(new URL("/account?do=picture", base)), true);
        matcher = match;
        routes.add(respond);
        loads++;
      },
      async unroute(match, respond) {
        assert.equal(match, matcher);
        if (respond) assert.equal(routes.delete(respond), true);
        else routes.clear();
        removed++;
        if (fault === "status unroute stalls" && loads === 3) await new Promise(() => {});
      },
      async evaluate(fn) {
        const source = fn.toString();
        if (fault === "503 then 0" && source.includes("w.__xhrStatus = []") && !loads) {
          runInNewContext(`(${source})(true)`, {
            window, document: { querySelector: () => form }, XMLHttpRequest: class {},
            sessionStorage: { removeItem() {}, setItem() {} }, AbortController, setTimeout, clearTimeout,
          });
        }
        if (source.includes("w.__xhrStatus = []") && fault === "observer install stalls") await new Promise(() => {});
        if (source.includes('setAttribute("data-smoke-old"') && fault === "redirect setup fails") throw refused;
        if (source.includes("loaded: w.__xhrStatus?.join()")) return { error: null, loaded: "204", busy: null, path: "/account" };
        if (source.includes("loaded: w.__xhrStatus.join()")) {
          return { error: status === 0 && fault === "503 then 0" ? window.__uploadError : status === 0 || status === 600 ? 0 : status === 304 ? 304 : null, busy: null, loaded: String(status), files: 0 };
        }
        if (source.includes("XMLHttpRequest.prototype.send = w.__xhrSend")) {
          restored++;
          if (fault === "restore stalls") await new Promise(() => {});
        }
      },
      async setInputFiles() {
        if (fault === "abort press fails" && loads === 1) throw refused;
      },
      async click() {
        const respond = [...routes].at(-1);
        await respond({
          request: () => ({ method: () => "POST" }),
          async abort() {
            status = 0;
            sent.push("abort");
            for (const code of [503, 0]) form.dispatchEvent(new CustomEvent("corten:error", { detail: { status: code } }));
          },
          async fulfill(answer) {
            status = answer.status;
            sent.push(answer.headers?.["corten-location"] ?? status);
            if (fault === "status reply stalls" && loads === 3) await new Promise(() => {});
          },
        });
      },
      async waitForTimeout(ms) { if (ms === 300) quietWaits.push(loads); },
      async waitForFunction() {
        if (loads === 3 && fault === "quiet wait stalls") await new Promise(() => {});
        if (loads === 3 && fault === "quiet browser timeout") throw new playwrightErrors.TimeoutError("quiet");
      },
    };
    const result = uploadReplies(page, [], Buffer.from("png")).then(() => "resolved", (error) => error);
    if (fault.endsWith("stalls")) {
      await nextTurn();
      assert.equal(output.filter((line) => line.startsWith("ok")).length, 0);
      t.mock.timers.tick(fault === "quiet wait stalls" ? 9000 : 5000);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      const step = fault === "status unroute stalls" ? "remove route" : "fulfill";
      assert.equal(outcome?.message, fault === "quiet wait stalls" ? "account upload replies: wait for completion timed out after 9000 ms"
        : fault === "observer install stalls"
        ? "account upload replies: install page observers timed out after 5000 ms"
        : fault === "restore stalls" ? "account upload replies: restore page observers timed out after 5000 ms"
        : `upload error 204: ${step} timed out after 5000 ms`);
    } else {
      assert.equal(await result, fault === "none" || fault === "503 then 0" || fault === "quiet browser timeout" ? "resolved" : refused);
      if (fault === "quiet browser timeout") assert.deepEqual(quietWaits, [3, 4]);
      if (fault === "503 then 0") assert.match(output[0], /^FAIL .*network fails.*\(503\)/);
    }
    if (fault.endsWith("stalls")) assert.ok(!output.some((line) => line.startsWith("ok")));
    assert.deepEqual([...routes], [other]);
    assert.equal(loads, removed);
    assert.equal(restored, 1);
    assert.deepEqual(sent, {
      "quiet wait stalls": ["abort", "/account", 204],
      "quiet browser timeout": ["abort", "/account", 204, 205, 304, 600],
      "503 then 0": ["abort", "/account", 204, 205, 304, 600],
      "restore stalls": ["abort", "/account", 204, 205, 304, 600],
      "observer install stalls": [],
      "abort press fails": [],
      "redirect setup fails": ["abort"],
      "status unroute stalls": ["abort", "/account", 204],
      "status reply stalls": ["abort", "/account", 204, "abort"],
      none: ["abort", "/account", 204, 205, 304, 600],
    }[fault]);
  });
}

for (const fault of ["leave fails", "upload route stalls", "upload close stalls", "module route stalls", "module reply stalls", "module disposal stalls", "module close stalls", "none"]) {
  test("abandoned uploads clean up their own browser fixtures: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const refused = new Error("navigation failed with an upload held");
    const calls = [];
    const moduleUrl = new URL("/corten-upload.js", base).href;
    let opened = 0;
    const browser = { async newContext() {
      const name = opened++ === 0 ? "upload" : "module";
      calls.push(name + ": open");
      let match;
      let handler;
      let listener;
      const context = {
        async addCookies() {},
        async close() {
          calls.push(name + ": close");
          if (fault === name + " close stalls") await new Promise(() => {});
        },
        async newPage() {
          return {
            on(event, fn) { assert.equal(event, "request"); listener = fn; },
            off(event, fn) { assert.equal(event, "request"); assert.equal(fn, listener); calls.push(name + ": detach listener"); },
            async route(at, dispatch) {
              [match, handler] = [at, dispatch];
              if (fault === name + " route stalls") await new Promise(() => {});
            },
            async unroute(at, dispatch) { assert.equal(at, match); assert.equal(dispatch, handler); calls.push(name + ": remove route"); },
            async goto() {},
            async evaluate(fn) {
              return fn.toString().includes("location.pathname") ? (name === "upload" ? "/" : "/news") : 1;
            },
            async setInputFiles() {},
            async click(selector) {
              if (selector.includes("button")) {
                await handler({
                  request() { return { method: () => "POST", url: () => moduleUrl }; },
                  async fulfill() {
                    calls.push(name + ": answer");
                    if (name === "module" && fault === "module reply stalls") await new Promise(() => {});
                  },
                });
              } else if (name === "upload" && fault === "leave fails") throw refused;
            },
            async waitForFunction() {},
            async waitForTimeout() {},
            async $() { return null; },
            request: { async get(url) {
              return {
                async text() { return '<form enctype="multipart/form-data"></form>'; },
                async dispose() {
                  if (url !== moduleUrl) return;
                  calls.push(name + ": dispose response");
                  if (fault === "module disposal stalls") await new Promise(() => {});
                },
              };
            } },
          };
        },
      };
      return context;
    } };
    const page = { context: () => ({ browser: () => browser, cookies: async () => [] }) };
    const result = abandonedUploads(page, Buffer.from("png")).then(() => "resolved", (error) => error);
    const inFirst = fault === "leave fails" || fault.startsWith("upload ");
    if (fault.endsWith("stalls")) {
      await nextTurn();
      assert.equal(output.filter((line) => line.startsWith("ok")).length, inFirst ? 0 : 1);
      const ms = fault.endsWith("close stalls") ? 30_000 : 5000;
      t.mock.timers.tick(ms);
      const outcome = await Promise.race([result, nextTurn("pending")]);
      const name = inFirst ? "leave a waiting upload" : "leave an upload while its module loads";
      const step = fault.endsWith("route stalls") ? "install route"
        : fault.endsWith("close stalls") ? "close context"
        : fault === "module reply stalls" ? "settle the held module" : "dispose of the module response";
      assert.equal(outcome?.message, name + ": " + step + " timed out after " + ms + " ms");
    } else {
      assert.equal(await result, fault === "leave fails" ? refused : "resolved");
    }
    const expected = ["upload: open"];
    if (fault !== "leave fails" && fault !== "upload route stalls") expected.push("upload: answer");
    expected.push("upload: remove route", "upload: close");
    if (!inFirst) {
      expected.push("module: open");
      if (fault !== "module route stalls") expected.push("module: answer", "module: dispose response");
      expected.push("module: detach listener", "module: remove route", "module: close");
    }
    assert.deepEqual(calls, expected);
    assert.equal(output.filter((line) => line.startsWith("ok")).length, inFirst ? 0 : fault === "none" ? 2 : 1);
  });
}

test("the upload throttle resets and detaches even when upload and reset both fail", async (t) => {
  const { withUploadThrottle } = await import("./uploads.mjs");
  const error = new Error("upload failed");
  const events = [];
  const log = t.mock.method(console, "error", () => {});
  const throttle = {
    async send(_, options) {
      events.push(options.uploadThroughput);
      if (options.uploadThroughput === -1) throw new Error("reset failed");
    },
    async detach() { events.push("detach"); },
  };
  await assert.rejects(withUploadThrottle(throttle, async () => { throw error; }), (e) => e === error);
  assert.deepEqual(events, [2 << 20, -1, "detach"]);
  assert.match(String(log.mock.calls[0].arguments[1]), /reset failed/);
});
