import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { test } from "node:test";
import { watchStepScripts } from "../../examples/ui-gallery/smoke/step-scripts.mjs";

const base = "http://127.0.0.1:18482";
const runtime = base + "/corten/version/corten.js?private=canary";
const number = base + "/assets/version/scripts/ui.number_field.js";
const fail = (/** @type {EventEmitter} */ page, /** @type {string} */ url, /** @type {string} */ errorText) =>
  page.emit("requestfailed", { url: () => url, failure: () => ({ errorText }) });
const response = (/** @type {EventEmitter} */ page, /** @type {string} */ url, /** @type {number} */ status) =>
  page.emit("response", { url: () => url, status: () => status });

test("Gallery step scripts distinguish interface changes, cancellation, and an HTTP error", () => {
  const page = new EventEmitter();
  const report = watchStepScripts(page, base);
  fail(page, runtime, "net::ERR_NETWORK_CHANGED");
  fail(page, runtime, "net::ERR_CONNECTION_CLOSED"); // Do not overwrite the first failure.
  fail(page, number, "net::ERR_ABORTED");
  response(page, number, 404);
  assert.deepEqual(report(), {
    status: [["number field", 404]],
    failed: [["runtime", "network-changed"], ["number field", "cancelled"]],
  });
});

test("Gallery step reports do not disclose unknown error text or unrelated resources", () => {
  const page = new EventEmitter();
  const report = watchStepScripts(page, base);
  fail(page, number.replace("127.0.0.1", "localhost"), "net::ERR_CONNECTION_RESET");
  response(page, base + "/corten/version/view.js", 500);
  fail(page, runtime, "net::ERR_CONNECTION_RESET canary");
  fail(page, number, "net::ERR_CONNECTION_RESET");
  assert.deepEqual(report(), {
    status: [],
    failed: [["runtime", "unclassified"], ["number field", "connection-reset"]],
  });
  assert.doesNotMatch(JSON.stringify(report()), /canary|https?:/);
});
