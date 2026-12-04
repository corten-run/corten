// Apparatus tests only. No synthetic fixture below is a native contender capture.
import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { gzipSync } from "node:zlib";
import { chromium } from "@playwright/test";
import ts from "../typescript.mjs";
import { EventEmitter, once } from "node:events";
import { performance } from "node:perf_hooks";
import { nativeForm, observeLeptosSubmit, observeNetwork, sanitizeNative } from "./observe.mjs";
import { leptosActionProbesProved, leptosAssetScript, leptosPayloadSha256, leptosWasmInitiator, leptosWriteEndpoint, singleFetchData, writeDestination, navigationDestination, normalizeReactRouterCase } from "./navigation.mjs";
import { PlatformLifecycle } from "./lifecycle.mjs";
import { mutationProbes } from "./probes.mjs";
import { installResourceObserver } from "./resources.mjs";
import { parseNativeFunction, resolveNativeURL, scopedDestination } from "./scopes.mjs";
import { classifyCancellation, nativeOriginId, NativeNetworkAudit } from "./cancellations.mjs";

const action = Buffer.from(JSON.stringify([{ _1: 2 }, "data", { _3: 4 }, "message", "Observed"]));
const loader = Buffer.from(JSON.stringify([{ _1: 2 }, "routes/marketplace", { _3: 4 }, "data", {}]));
const form = { method: "POST", action: "/marketplace/fr-FR/item_2", fields: ["email", "target_price"],
  enhancement: { path: "/marketplace/fr-FR/item_2", transport: "router" },
  router: { basis: "mounted-react-router-Form", wirePath: "/marketplace/fr-FR/item_2.data", routes: ["root", "routes/marketplace"] } };
const env = { app: "react-router", architecture: "react-router", js: true, form };
const post = { id: "observed", method: "POST", path: form.router.wirePath, status: 200, transport: "router", input: { email: "a@b.test", target_price: "1,25" }, components: [],
  resource: "fetch", type: "text/x-script; charset=utf-8", completed: true, failure: null, nativeData: singleFetchData(action, "POST") };

test("Leptos enhanced writes require an observed submit, exact endpoint, and all four bound action fields", async (t) => {
  const base = { method: "POST", action: "/marketplace/fr-FR/item_2", leptosAction: "/api/marketplace-alert" };
  const origin = "http://127.0.0.1:38080", first = "/marketplace/fr-FR/item_1";
  const digest = (url) => createHash("sha256").update(url).digest("hex");
  const page = { url: () => origin + base.action };
  const inspect = (form, js = true, app = "leptos") => nativeForm(page, { form: { ...form }, markers: { leptos: true } }, app, js);
  const observed = await inspect(base);
  const formNode = "6191f181-2fb0-4a0c-8aad-83ac8e65aec3", formActionSha256 = digest(page.url() + "?seller=&sort=asc");
  Object.assign(observed.enhancement, { formNode, formActionSha256 });
  const { path, transport } = observed.enhancement;
  const step = { id: "submit", path: base.action, query: {}, input: { email: "a@b.test", target_price: "1,25" } };
  const payload = (body, type = "application/x-www-form-urlencoded") => leptosPayloadSha256({
    method: () => "POST", headers: () => ({ "content-type": type }), postData: () => body,
  });
  const fields = "item_id=item_2&target_price=1%2C25&tag=fr-FR&email=a%40b.test";
  const submitReceipt = { formNode, formActionSha256, method: "POST", endpoint: path,
    documentSha256: observed.enhancement.documentSha256, at: 2000, timeOrigin: 1926, elapsedMs: 74,
    prevented: true, preventionBasis: "window-bubble" };
  const row = { formBefore: observed, leptosSubmit: submitReceipt, at: 70, dispatchStartedAt: 99, timing: { settledObservedMs: 20 },
    resourcesAtDOM: { at: 120 }, resources: { at: 145.25 }, dom: { readWindow: { startedAt: 2028, finishedAt: 2031 } }, domObservedAt: 131.1,
    readback: { outcome: "read", startedAt: 2032, finishedAt: 2035, clock: { startedAt: 132.1, finishedAt: 135.3 } } };
  const answer = '{"message":"Alerte cr\u00e9\u00e9e"}';
  const posted = { method: "POST", path, query: {}, transport, resource: "fetch", urlSha256: digest(origin + path), status: 200, completed: true, failure: null,
    bodySha256: digest(answer), bytes: { decodedBody: Buffer.byteLength(answer), encodedBody: 42 },
    leptos: { documentSha256: submitReceipt.documentSha256, at: 2001, payloadSha256: payload(fields) } };
  const document = { method: "GET", path: first, resource: "document", status: 200, completed: true, failure: null, urlSha256: digest(origin + first) };
  const initial = { action: { kind: "initial", path: first }, requests: [document] };
  const previous = { dom: { observer: "mounted-form-document" } };
  const glue = origin + "/pkg/item_page.js", wasm = origin + "/pkg/item_page.wasm";
  const frames = [
    { scriptId: "1", url: glue, functionName: "__wbg_fetch_8d9b732df7467c44" },
    { scriptId: "2", url: wasm, functionName: "$func252" },
    { scriptId: "2", url: wasm, functionName: "$wasm_bindgen_example___convert__closures_____invoke_example" },
    { scriptId: "1", url: glue, functionName: "c" },
  ];
  const cdp = { request: { method: "POST", url: origin + path }, frameId: "f", type: "Fetch", documentURL: page.url(), initiator: { type: "script", stack: { callFrames: frames } } };
  const context = { context: 7, uniqueId: "unique-f", frame: "f", default: true, live: true };
  const parse = (scriptId, url, scriptLanguage, isModule) =>
    leptosAssetScript({ scriptId, url, scriptLanguage, isModule, hasSourceURL: false, executionContextId: 7 }, context);
  const scriptRecord = (parsed, receivedAt) => {
    const { url, ...fields } = parsed;
    const bytes = fields.kind === "glue" ? "export const glue = 1;" : Buffer.from("0061736d01000000", "hex");
    return { event: "leptos-asset-script", ...fields, urlSha256: digest(url), receivedAt,
      code: { startedAt: receivedAt + 0.1, finishedAt: receivedAt + 0.2, sha256: digest(bytes), bytes: bytes.length } };
  };
  const scriptRows = [scriptRecord(parse("1", glue, "JavaScript", true), 34), scriptRecord(parse("2", wasm, "WebAssembly", false), 38)];
  const scripts = new Map(scriptRows.map((r) => [r.script, r]));
  assert.equal(parse("2", wasm, "JavaScript", false), null);
  const receipt = leptosWasmInitiator(cdp, scripts);
  assert.deepEqual(receipt, { glue: "1", wasm: "2", glueSha256: digest(glue), wasmSha256: digest(wasm) });
  assert.equal(leptosWasmInitiator(cdp), null);
  assert.equal(leptosWasmInitiator(cdp, new Map([["1", scriptRows[0]], ["2", { ...scriptRows[1], uniqueId: "other-world" }]])), null);
  const wrapper = { scriptId: "3", url: "", functionName: "globalThis.fetch" };
  const stack = (callFrames) => ({ ...cdp, initiator: { ...cdp.initiator, stack: { callFrames } } });
  assert.deepEqual(leptosWasmInitiator(stack([wrapper, ...frames]), scripts), receipt);
  for (const callFrames of [[], frames.slice(0, 2), [wrapper, wrapper, ...frames], [{ ...wrapper, url: glue }, ...frames],
    [{ ...frames[0], url: "http://other.invalid/pkg/item_page.js?canary=SECRET" }, ...frames.slice(1)],
    [frames[0], { ...frames[1], scriptId: "1" }, ...frames.slice(2)], [frames[0], frames[1], { ...frames[2], functionName: "ordinary_fetch" }, frames[3]]])
    assert.equal(leptosWasmInitiator(stack(callFrames), scripts), null);
  const exchange = (request, method, urlSha256, at, fields = {}, clock = fields.at ?? at / 1000) => [
    { event: "Network.requestWillBeSent", request, method, urlSha256, frame: "f", loader: "l", receivedAt: at, at: clock, redirectStatus: null, ...fields },
    { event: "Network.responseReceived", request, frame: "f", loader: "l", status: 200, receivedAt: at + 1, at: clock + .001, timing: { requestTime: clock, receiveHeadersEnd: .5 } },
    { event: "Network.loadingFinished", request, receivedAt: at + 2, at: clock + .002 },
  ];
  const dispatch = { type: "Fetch", sameDocumentOrigin: true, document: { urlSha256: submitReceipt.documentSha256 }, initiator: { type: "script" }, wall: 2001, at: 1.01, leptosInitiator: receipt };
  const ns = { event: "native-network-observer", namespaceKind: "observer-assigned", targetId: "f", observerSession: "test-session" };
  const assets = [exchange("js", "GET", digest(glue), 31), exchange("wasm", "GET", digest(wasm), 35)];
  const bodyReceipt = ([load, , terminal], bodySha256, bytes) => ({ event: "native-response-body", request: load.request, frame: load.frame,
    loader: load.loader, method: load.method, urlSha256: load.urlSha256, status: 200, targetId: ns.targetId, observerSession: ns.observerSession,
    originId: nativeOriginId(ns, load, 0), hop: 0, dispatchAt: load.at, queuedAt: terminal.receivedAt + 0.1,
    startedAt: terminal.receivedAt + 0.2, receivedAt: terminal.receivedAt + 0.5, bodySha256, bytes });
  const postExchange = exchange("post", "POST", posted.urlSha256, 101, dispatch);
  const postBody = bodyReceipt(postExchange, posted.bodySha256, posted.bytes.decodedBody);
  const bodies = assets.map((load, index) => bodyReceipt(load, scriptRows[index].code.sha256, scriptRows[index].code.bytes));
  const journal = { target: { target: "f" }, boundaries: { startedAt: 7, terminalStartedAt: 150, endedAt: 153 },
    documents: [{ observer: previous.dom.observer, frame: "f", loader: "l", path: base.action, observedAt: 95,
    identityObservation: { uniqueId: context.uniqueId, documentSha256: submitReceipt.documentSha256, finishedAt: 96 } }],
  events: [...assets.flat(), ...postExchange,
    ...scriptRows, { event: "Runtime.executionContextCreated", ...context, receivedAt: 25 }, ns,
    { event: "native-clock-sample", phase: "initial-native-clock", startedAt: 4.9, receivedAt: 5.1, at: .914 },
    { event: "native-clock-sample", phase: "leptos-submit-native-clock", startedAt: 97, receivedAt: 98, at: 1.0065, navigationStart: .935 },
    { event: "native-clock-sample", phase: "terminal-native-clock", startedAt: 150.9, receivedAt: 151.1, at: 1.060 }, postBody, ...bodies] };
  const read = (current = row, request = posted, firstStep = initial, platformLifecycle = journal) => leptosWriteEndpoint(current, request, step,
    { steps: [firstStep, previous, current], clock: { timeOrigin: 1900, startedAt: 20 }, platformLifecycle });
  assert.equal(path, base.leptosAction);
  assert.equal(read(), base.leptosAction);
  assert.equal(read({ ...row, leptosSubmit: { ...submitReceipt, preventionBasis: undefined } }), null);
  await t.test("refuses a POST the independent clock places before the submit", () => {
    const shifted = structuredClone(journal);
    for (const e of shifted.events.filter((e) => e.request === "post")) {
      if (e.at !== undefined) e.at -= .020;
      if (e.dispatchAt !== undefined) e.dispatchAt -= .020;
      if (e.timing) e.timing.requestTime -= .020;
    }
    shifted.events.find((e) => e.event === "native-response-body" && e.request === "post").originId =
      nativeOriginId(ns, shifted.events.find((e) => e.event === "Network.requestWillBeSent" && e.request === "post"), 0);
    assert.equal(read(row, posted, initial, shifted), null);
  });
  await t.test("requires the entire dispatch interval and receipt to follow the submit", () => {
    const earlyReceipt = structuredClone(journal);
    earlyReceipt.events.find((e) => e.event === "Network.requestWillBeSent" && e.request === "post").receivedAt = 99.2;
    const overlap = structuredClone(journal);
    const post = overlap.events.find((e) => e.event === "Network.requestWillBeSent" && e.request === "post");
    const body = overlap.events.find((e) => e.event === "native-response-body" && e.request === "post");
    for (const e of overlap.events.filter((e) => e.request === "post")) {
      if (e.at !== undefined) e.at -= .00095;
      if (e.timing) e.timing.requestTime -= .00095;
    }
    body.dispatchAt = post.at;
    body.originId = nativeOriginId(ns, post, 0);
    for (const [saved, label] of [[earlyReceipt, "received before submit"], [overlap, "dispatch could be before submit"]]) {
      assert.equal(read(row, posted, initial, saved), null, label);
      const open = { ...saved, boundaries: { startedAt: saved.boundaries.startedAt }, events: saved.events.filter((e) => e.phase !== "terminal-native-clock") };
      assert.equal(leptosWriteEndpoint(row, posted, step, { steps: [initial, previous, row],
        clock: { timeOrigin: 1900, startedAt: 20 } }, open), null, label);
    }
  });
  await t.test("requires a unique pre-submit clock from the same document", () => {
    const a = journal.events.find((e) => e.phase === "leptos-submit-native-clock"), without = journal.events.filter((e) => e !== a);
    for (const events of [without, [...journal.events, a], [...without, { ...a, at: 1.008, receivedAt: 110 }],
      [...without, { ...a, navigationStart: .96 }], [...journal.events, { event: "Page.frameNavigated", frame: "f", loader: "other", receivedAt: 98.5 }]])
      assert.equal(read(row, posted, initial, { ...journal, events }), null);
  });
  await t.test("replay requires the terminal clock and agreement with the opening sample", () => {
    const open = { ...journal, boundaries: { startedAt: journal.boundaries.startedAt },
      events: journal.events.filter((e) => e.phase !== "terminal-native-clock") };
    assert.equal(read(row, posted, initial, open), null, "sealed replay cannot use only the opening clock");
    assert.equal(leptosWriteEndpoint(row, posted, step, { steps: [initial, previous, row], clock: {
      timeOrigin: 1900, startedAt: 20 },
    }, open), path, "capture checks with the live opening clock");
    const conflict = structuredClone(journal);
    conflict.events.find((e) => e.phase === "terminal-native-clock").at += .030;
    assert.equal(read(row, posted, initial, conflict), null);
  });
  await t.test("refuses a readback outside its own completed write", () => {
    for (const [startedAt, finishedAt] of [[1975, 1981], [2002, 2010], [2032, 2023], [2023, 2024], [2029, 2035], [2033, 2045], [2033, 2046]]) {
      const readback = { ...row.readback, startedAt, finishedAt };
      assert.equal(read({ ...row, readback }), null, `${startedAt}..${finishedAt}`);
    }
    assert.equal(read({ ...row, dom: undefined }), null, "DOM read completion missing");
  });
  await t.test("same-millisecond DOM/readback/checkpoint observations keep their monotonic order", () => {
    const readback = { ...row.readback, startedAt: 2031, finishedAt: 2031, clock: { startedAt: 131.2, finishedAt: 131.4 } };
    const sameTick = { ...row, readback, resources: { at: 131.5 } };
    assert.equal(read(sameTick), path);
    for (const clock of [{ startedAt: 131.05, finishedAt: 131.4 }, { startedAt: 131.4, finishedAt: 131.2 },
      { startedAt: 131.2, finishedAt: 131.55 }, null]) assert.equal(read({ ...sameTick, readback: { ...readback, clock } }), null);
    assert.equal(read({ ...sameTick, domObservedAt: undefined }), null);
  });
  const withPostBody = (patch) => ({ ...journal, events: journal.events.map((e) => e === postBody ? { ...e, ...patch } : e) });
  await t.test("binds the POST response digest independently of the request payload", () => {
    assert.equal(read(row, posted, initial, withPostBody({ bodySha256: posted.leptos.payloadSha256 })), null, "request payload is not the response");
    assert.equal(read(row, { ...posted, bodySha256: null }), null);
  });
  await t.test("binds the POST decoded response length, not the encoded length", () => {
    assert.equal(read(row, posted, initial, withPostBody({ bytes: posted.bytes.encodedBody })), null, "encoded length is not the decoded length");
    assert.equal(read(row, { ...posted, bytes: { ...posted.bytes, decodedBody: null } }), null);
  });
  await t.test("refuses POST bodies swapped between same-URL successes", () => {
    const later = exchange("later-post", "POST", posted.urlSha256, 131, { ...dispatch, at: 1.04, wall: 2031 });
    const otherBody = bodyReceipt(later, digest("another response"), 16);
    const swapped = withPostBody({ bodySha256: otherBody.bodySha256, bytes: otherBody.bytes });
    swapped.events.push(...later, { ...otherBody, bodySha256: postBody.bodySha256, bytes: postBody.bytes });
    assert.equal(read(row, posted, initial, { ...journal, events: [...journal.events, ...later, otherBody] }), path);
    assert.equal(read(row, posted, initial, swapped), null);
  });
  await t.test("requires the exact POST hop and a body observation by action settlement", () => {
    assert.equal(read(row, posted, initial, withPostBody({ receivedAt: 121 })), null, "after the DOM checkpoint");
    assert.equal(read(row, posted, initial, withPostBody({ receivedAt: 119.5 })), null, "before the DOM checkpoint is not enough");
    for (const patch of [{ originId: nativeOriginId(ns, postExchange[0], 1) }, { hop: 1 }, { dispatchAt: 1.011 },
      { observerSession: "other" }, { targetId: "other" }, { frame: "other" }, { loader: "other" },
      { method: "GET" }, { urlSha256: digest(origin + first) }, { status: 201 }, { event: "native-document-body" },
      { queuedAt: 102 }, { startedAt: 103 }, { receivedAt: 103.15 }, { startedAt: undefined }])
      assert.equal(read(row, posted, initial, withPostBody(patch)), null, Object.keys(patch)[0]);
    assert.equal(read(row, posted, initial, { ...journal, events: journal.events.filter((e) => e !== postBody) }), null);
    assert.equal(read(row, posted, initial, { ...journal, events: [...journal.events, postBody] }), null);
  });
  await t.test("a shifted browser epoch cannot move the submit after the received terminal", () => {
    const shifted = structuredClone(journal);
    shifted.events[6].wall = 2018;
    assert.equal(read({ ...row, leptosSubmit: { ...submitReceipt, at: 2017 } },
      { ...posted, leptos: { ...posted.leptos, at: 2018 } }, initial, shifted), null);
    const futureTerminal = structuredClone(journal);
    futureTerminal.events[8].at += .010;
    assert.equal(read(row, posted, initial, futureTerminal), null);
  });
  await t.test("requires ordered native response and terminal clocks", () => {
    for (const request of ["js", "wasm", "post"]) for (const [event, invalid] of [
      ["Network.responseReceived", undefined], ["Network.loadingFinished", undefined],
      ["Network.responseReceived", 0], ["Network.loadingFinished", 0],
    ]) {
      const changed = structuredClone(journal);
      const selected = changed.events.find((r) => r.request === request && r.event === event);
      if (invalid === undefined) delete selected.at;
      else selected.at = invalid;
      assert.equal(read(row, posted, initial, changed), null, `${request} ${event}: ${invalid}`);
    }
    const notification = structuredClone(journal);
    notification.events[1].at = notification.events[2].at + .001;
    assert.equal(read(row, posted, initial, notification), path, "response notification may lag behind transfer completion");
    notification.events[1].timing.receiveHeadersEnd = 2.5;
    assert.equal(read(row, posted, initial, notification), null, "actual headers cannot arrive after transfer completion");
  });
  await t.test("refuses matching digests for the wrong fallback action", () => {
    for (const wrong of ["https://other.invalid" + base.action + "?seller=&sort=asc", origin + first + "?seller=&sort=asc", page.url() + "?seller=&sort=desc"]) {
      const formActionSha256 = digest(wrong);
      assert.equal(read({ ...row, formBefore: { ...observed, enhancement: { ...observed.enhancement, formActionSha256 } },
        leptosSubmit: { ...submitReceipt, formActionSha256 } }), null);
    }
  });
  const earlyParse = structuredClone(journal);
  earlyParse.events[10].receivedAt = 35.5; // GET dispatched, no response headers yet.
  assert.equal(read(row, posted, initial, earlyParse), null);
  const streaming = structuredClone(journal);
  streaming.events[10].receivedAt = 36.5; // Headers arrived; body may still be streaming.
  assert.equal(read(row, posted, initial, streaming), path);
  for (const mutate of [
    (j) => { j.events[10].code.sha256 = digest("a different compiled module"); },
    (j) => { j.events[9].code.bytes++; },
    (j) => { j.events[9].code.startedAt = 33; },
    (j) => { j.events[10].code.finishedAt = 100; },
    (j) => { delete j.events[10].code; },
    (j) => { j.events.pop(); },
    (j) => { j.events.at(-1).receivedAt = 36.5; },
    (j) => { j.events.at(-1).observerSession = "different-session"; },
    (j) => { j.events.at(-1).dispatchAt += 0.001; },
    (j) => { j.events.push({ ...j.events.at(-1) }); },
  ]) {
    const changed = structuredClone(journal); mutate(changed); assert.equal(read(row, posted, initial, changed), null);
  }
  // Chromium can report the same compiled Wasm script ID again in a new
  // document. An earlier parse cannot replace the current context's parse.
  const previousWasm = { ...scriptRows[1], context: 6, uniqueId: "old-world", receivedAt: 12 };
  assert.equal(read(row, posted, initial, { ...journal, events: [previousWasm, ...journal.events] }), base.leptosAction);
  assert.equal(read(row, posted, initial, { ...journal, events: [previousWasm, ...journal.events.filter((e) => e !== scriptRows[1])] }), null);
  for (const patch of [{ path: base.action }, { method: "GET" }, { resource: "document" }, { transport: "document" },
    { query: { sort: "desc" } }, { query: [] }, { query: null }, { urlSha256: "a".repeat(64) }, { completed: false }, { failure: "aborted" }, { captureError: "unreadable" }])
    assert.equal(read(row, { ...posted, ...patch }), null);
  for (const submit of [null, { ...submitReceipt, prevented: false }, { ...submitReceipt, at: 2002 }, { ...submitReceipt, documentSha256: "b".repeat(64) },
    { ...submitReceipt, formNode: "other-form" }, { ...submitReceipt, formActionSha256: digest(origin + base.action) },
    { ...submitReceipt, method: "GET" }, { ...submitReceipt, endpoint: "/api/different" }])
    assert.equal(read({ ...row, leptosSubmit: submit }), null);
  for (const body of [fields.replace("item_2", "item_9"), fields.replace("fr-FR", "en-US"), fields + "&tag=fr-FR", fields + "&unknown=CANARY",
    fields.replace("&tag=fr-FR", ""), fields + "&target_price=1%2C25"])
    assert.equal(read(row, { ...posted, leptos: { ...posted.leptos, payloadSha256: payload(body) } }), null);
  assert.equal(payload(fields, "multipart/form-data"), null);
  assert.equal(payload(fields + "X".repeat(4096)), null);
  for (const [port, url] of [[38081, "http://127.0.0.1:38081" + path], [38080, origin + path + "?unknown=1"]]) {
    const pair = { ...observed, enhancement: { ...observed.enhancement, port, endpointSha256: digest(url) } };
    assert.equal(read({ ...row, formBefore: pair }, { ...posted, urlSha256: digest(url) }), null);
  }
  for (const requests of [[], [document, document], [{ ...document, status: 302 }], [{ ...document, urlSha256: posted.urlSha256 }]])
    assert.equal(read(row, posted, { ...initial, requests }), null);
  for (const patch of [{ leptosAction: null }, { leptosAction: "https://other.invalid/api/marketplace-alert" },
    { action: "/marketplace/fr-FR/item_3" }, { method: "GET" }])
    assert.equal(read({ ...row, formBefore: await inspect({ ...base, ...patch }) }), null);
  for (const other of [await inspect(base, false), await inspect(base, true, "rails"), { ...observed, enhancement: null }]) {
    assert.equal(other.action, base.action);
    assert.equal(read({ ...row, formBefore: other }), null);
  }
  for (const edit of [j => { delete j.events[6].leptosInitiator; }, j => { j.events[6].loader = "other"; },
    j => { j.events[6].wall = 1800; }, j => { j.events[6].wall = 1999.5; }, j => { j.events[6].wall = submitReceipt.at; },
    j => { j.events[7].timing.requestTime += 0.010; }, j => { j.events[8].receivedAt = 120; },
    j => { j.events[5].event = "Network.loadingFailed"; }, j => { j.documents[0].identityObservation.finishedAt = 102; },
    j => { j.events[6].initiator.type = "parser"; },
    j => { j.events.push({ ...j.events[0], urlSha256: digest(origin + "/other.js"), redirectStatus: 302 }); },
    j => { j.events[10].kind = "glue"; }, j => { j.events[10].uniqueId = "other-world"; }, j => { j.events[10].receivedAt = 102; },
    j => { j.events.push(j.events[10]); },
    j => { j.events.push({ event: "Runtime.executionContextDestroyed", context: 7, receivedAt: 98 }); },
    j => { j.events.push(...exchange("duplicate", "POST", posted.urlSha256, 106, dispatch)); }]) {
    const saved = structuredClone(journal); edit(saved); assert.equal(read(row, posted, initial, saved), null);
  }
  const documentSha256 = digest("https://other.invalid/unrelated");
  const changed = { ...row, formBefore: { ...observed, enhancement: { ...observed.enhancement, documentSha256 } },
    leptosSubmit: { ...submitReceipt, documentSha256 } };
  assert.equal(read(changed, { ...posted, leptos: { ...posted.leptos, documentSha256 } }), null);
  assert.equal(read({ ...row, leptosSubmit: { ...submitReceipt, at: 1800 } }, { ...posted, leptos: { ...posted.leptos, at: 1801 } }), null);
  // The earlier preparation clock cannot make this a post-settlement DOM read.
  assert.equal(read({ ...row, resourcesAtDOM: { at: 102 } }), null);
  assert.equal(read({ ...row, at: 80 }), null);
});

test("a real submit-shaped or click-only JavaScript fetch cannot stand in for the Leptos Wasm initiator", { timeout: 30000 }, async () => {
  const path = "/marketplace/fr-FR/item_2", endpoint = "/api/marketplace-alert";
  const step = { path, input: { email: "a@b.test", target_price: "1,25" } };
  const answer = Buffer.from('{"message":"Alerte cr\u00e9\u00e9e"}'), gzipped = gzipSync(answer);
  const answerSha256 = createHash("sha256").update(answer).digest("hex");
  const server = createServer((req, res) => {
    if (req.url === endpoint && req.method === "POST") {
      req.resume(); res.writeHead(200, { "content-type": "application/json; charset=utf-8", "content-encoding": "gzip" }); res.end(gzipped); return;
    }
    const handler = req.url === path ? "submit" : "click";
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><section class="marketplace__alert"><form method="post" action="${path}" data-leptos-alert-action="${endpoint}">
      <input name="tag" type="hidden" value="fr-FR"><input name="item_id" type="hidden" value="item_2">
      <input name="email" value="a@b.test"><input name="target_price" value="1,25"><button type="submit">Notify me</button>
      </form></section><script>
      const form = document.querySelector("form");
      ${handler === "submit" ? "form" : 'form.querySelector("button")'}.addEventListener("${handler}", (event) => {
        event.preventDefault();
        fetch("${endpoint}", { method: "POST", body: new URLSearchParams(new FormData(form)) });
      });
      if (location.search === "?requestSubmit") {
        form.addEventListener("submit", event => event.preventDefault());
        form.querySelector("button").addEventListener("click", () => form.requestSubmit(form.querySelector("button")));
      }
      </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const origin = `http://127.0.0.1:${server.address().port}`;
    for (const [query, shouldSubmit] of [["", true], ["?offers=all", false], ["?requestSubmit", true]]) {
      const page = await browser.newPage();
      try {
        const network = observeNetwork(page);
        const cdp = await page.context().newCDPSession(page), requests = [];
        cdp.on("Network.requestWillBeSent", (e) => { if (e.request.method === "POST") requests.push(e); });
        const lifecycle = new PlatformLifecycle(cdp, null, { javaScriptEnabled: true });
        await lifecycle.enable(); network.attachCDP(cdp, lifecycle); await lifecycle.enableDomains();
        await page.goto(origin + path + query);
        const formBefore = await nativeForm(page, { form: { method: "POST", action: path, leptosAction: endpoint }, markers: { leptos: true } }, "leptos", true);
        network.bindForm(formBefore);
        const binding = await observeLeptosSubmit(page, formBefore), offset = network.rows.length;
        assert.ok(binding);
        await page.locator('button[type="submit"]').click();
        await network.settle(offset, performance.now() + 5000, true);
        const settledAt = performance.now();
        const leptosSubmit = await binding.finish();
        const posts = network.rows.slice(offset).filter((r) => r.method === "POST");
        assert.equal(posts.length, 1);
        assert.deepEqual(posts[0].input, step.input);
        assert.equal(posts[0].leptos.documentSha256, formBefore.enhancement.documentSha256);
        assert.equal(Boolean(leptosSubmit), shouldSubmit);
        if (shouldSubmit) assert.equal(leptosSubmit.formNode, binding.form.enhancement.formNode);
        assert.equal(requests.length, 1);
        const [body] = lifecycle.events.filter((e) => e.event === "native-response-body" && e.request === requests[0].requestId);
        const terminal = lifecycle.events.find((e) => e.event === "Network.loadingFinished" && e.request === requests[0].requestId);
        assert.equal(posts[0].bodySha256, answerSha256);
        assert.equal(posts[0].bytes.decodedBody, answer.length);
        assert.notEqual(posts[0].bytes.encodedBody, answer.length);
        assert.equal(body?.bodySha256, answerSha256);
        assert.equal(body.bytes, answer.length);
        assert.ok(terminal.receivedAt <= body.queuedAt && body.queuedAt <= body.startedAt
          && body.startedAt <= body.receivedAt && body.receivedAt <= settledAt);
        assert.equal(leptosWasmInitiator(requests[0]), null);
      } finally { await page.close(); }
    }
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("only the observed Leptos form node with its unchanged declaration can supply the submit receipt", { timeout: 30000 }, async () => {
  const path = "/marketplace/fr-FR/item_2", endpoint = "/api/marketplace-alert";
  const server = createServer((_req, res) => {
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><section class="marketplace__alert">
      <form method="post" action="${path}?sort=asc" data-leptos-alert-action="${endpoint}">
        <button type="submit">Notify me</button>
      </form></section><script>
        document.addEventListener("submit", event => event.preventDefault());
      </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const page = await browser.newPage();
    await page.addInitScript(installResourceObserver);
    const listenerCounts = () => page.evaluate(() => {
      const read = globalThis.__fullstackBrowserAudit.checkpoint();
      return [read.scopes.find((entry) => entry.scope === read.scope).owned.listeners, read.unattributed.listeners];
    });
    const url = `http://127.0.0.1:${server.address().port}${path}`;
    for (const change of [null, "replace", "move", "method", "action", "query", "endpoint"]) {
      await page.goto(url);
      const form = page.locator(".marketplace__alert form");
      const formBefore = await nativeForm(page, { form: { method: "POST", action: path, leptosAction: endpoint }, markers: { leptos: true } }, "leptos", true);
      const before = !change && await listenerCounts();
      const binding = await observeLeptosSubmit(page, formBefore);
      assert.ok(binding);
      if (!change) assert.deepEqual(await listenerCounts(), before, "Isolated observers are not application resources");
      await form.evaluate((node, change) => {
        if (change === "replace") node.replaceWith(node.cloneNode(true));
        if (change === "move") {
          node.before(node.cloneNode(true));
          // Exercise the still-connected but no-longer-mounted node.
          node.querySelector("button").id = "old";
        }
        if (change === "method") node.method = "get";
        if (change === "action") node.action = "/marketplace/fr-FR/item_3";
        if (change === "query") node.action = "?sort=desc";
        if (change === "endpoint") node.removeAttribute("data-leptos-alert-action");
      }, change);
      await page.locator(change === "move" ? "#old" : ".marketplace__alert button").click();
      const receipt = await binding.finish();
      if (change) assert.equal(receipt, null, change);
      else {
        assert.deepEqual(await listenerCounts(), before, "Submit observation must not change application counts");
        assert.equal(receipt?.prevented, true);
        assert.equal(receipt.formNode, binding.form.enhancement.formNode);
        assert.equal(receipt.formActionSha256, binding.form.enhancement.formActionSha256);
      }
    }
    for (const fault of ["arm", "finish"]) {
      await page.goto(url);
      const input = await nativeForm(page, { form: { method: "POST", action: path, leptosAction: endpoint }, markers: { leptos: true } }, "leptos", true);
      const session = await page.context().newCDPSession(page);
      let releaseDetach, detachStarted = false, timeout;
      const holdDetach = new Promise((resolve) => { releaseDetach = resolve; });
      const subject = { context: () => ({ newCDPSession: async () => ({
        send: async (method, params) => {
          if (fault === "finish" && method === "Runtime.callFunctionOn" && params.functionDeclaration.includes(".finish("))
            throw new Error("Injected lost finish command");
          const reply = await session.send(method, params);
          if (fault === "arm" && method === "Runtime.evaluate") throw new Error("Injected lost arm reply");
          return reply;
        },
        async detach() { detachStarted = true; await holdDetach; await session.detach(); },
      }) }) };
      const work = observeLeptosSubmit(subject, input);
      try {
        await Promise.race([
          assert.rejects(fault === "arm" ? work : work.then((binding) => binding.finish()),
            { message: "Leptos submit observer teardown unconfirmed" }),
          new Promise((_, reject) => { timeout = setTimeout(() => reject(new Error("Receipt refusal waited for detach")), 4000); }),
        ]);
        assert.equal(detachStarted, true);
      } finally { clearTimeout(timeout); releaseDetach(); }
    }
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("a page cannot time-shift a trusted Leptos submit before an earlier native POST", { timeout: 30000 }, async () => {
  const path = "/marketplace/fr-FR/item_2", endpoint = "/api/marketplace-alert";
  const server = createServer((req, res) => {
    if (req.method === "POST") { req.resume(); res.end("ok"); return; }
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><section class="marketplace__alert">
      <form method="post" action="${path}?seller=&amp;sort=asc" data-leptos-alert-action="${endpoint}"><button type="submit">Notify me</button></form>
      </section><script>
        const native = Object.getOwnPropertyDescriptor(Event.prototype, "timeStamp").get;
        Object.defineProperty(Event.prototype, "timeStamp", {get: () => 1});
        document.querySelector("form").addEventListener("submit", event => {
          event.preventDefault();
          window.nativeSubmitAt = native.call(event);
          Object.defineProperty(event, "timeStamp", {value: 2});
        });
      </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const page = await browser.newPage(), cdp = await page.context().newCDPSession(page);
    await cdp.send("Performance.enable"); await cdp.send("Network.enable");
    await page.goto(`http://127.0.0.1:${server.address().port}${path}`);
    const form = await nativeForm(page, { form: { method: "POST", action: path, leptosAction: endpoint }, markers: { leptos: true } }, "leptos", true);
    const binding = await observeLeptosSubmit(page, form);
    assert.ok(binding);
    const nav = (await cdp.send("Performance.getMetrics")).metrics.find(({ name }) => name === "NavigationStart").value;
    const beforeClick = new Promise((resolve) => cdp.on("Network.requestWillBeSent", (e) => {
      if (e.request.method === "POST") resolve((e.timestamp - nav) * 1000);
    }));
    await page.evaluate((url) => fetch(url, { method: "POST" }), endpoint);
    const nativePostAt = await beforeClick;
    await page.locator("form button").click();
    const submit = await binding.finish();
    assert.equal(submit.elapsedMs, await page.evaluate(() => window.nativeSubmitAt));
    assert.ok(nativePostAt < submit.elapsedMs, "the earlier native POST must not follow the trusted submit");
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("late preventDefault does not cancel the real Chromium form default action", { timeout: 30000 }, async () => {
  const path = "/marketplace/fr-FR/item_2", endpoint = "/api/marketplace-alert";
  const server = createServer((req, res) => {
    if (req.method === "POST" || req.url === "/sink") { req.resume(); res.end("fallback"); return; }
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><iframe name="sink" src="/sink"></iframe><section class="marketplace__alert">
      <form method="post" action="${path}?seller=&amp;sort=asc" target="sink" data-leptos-alert-action="${endpoint}">
        <button type="submit">Notify me</button>
      </form></section><script>
        document.querySelector("form").addEventListener("submit", event => setTimeout(() => {
          event.preventDefault();
          window.late = event.eventPhase === Event.NONE && event.defaultPrevented;
        }, 0));
      </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const page = await browser.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}${path}`);
    const form = await nativeForm(page, { form: { method: "POST", action: path, leptosAction: endpoint }, markers: { leptos: true } }, "leptos", true);
    const binding = await observeLeptosSubmit(page, form);
    assert.ok(binding);
    await Promise.all([page.waitForRequest((r) => r.method() === "POST" && new URL(r.url()).pathname === path),
      page.locator("form button").click()]);
    await page.waitForFunction(() => window.late === true);
    assert.equal((await binding.finish())?.prevented, false);
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("Leptos probes refuse a vulnerable server action or parser error even when the HTML fallback denies", { timeout: 30000 }, async () => {
  const path = "/marketplace/fr-FR/item_2", endpoint = "/api/marketplace-alert";
  const accepted = { item_id: "item_2", email: "accepted-action-control@example.test", target_minor: 125 };
  const profile = { js: true, key: "action-control", locale: "fr-FR",
    steps: [{ kind: "accepted-write", itemId: "item_2", input: { email: accepted.email, target_price: "1,25" } }, { itemId: "item_2" }] };
  const requests = [], alerts = [];
  let actionStatus = 403, posts = 0;
  const server = createServer(async (req, res) => {
    if (req.method === "POST") {
      posts++;
      let body = "";
      for await (const part of req) body += part;
      if (req.url === endpoint) {
        requests.push({ body: Object.fromEntries(new URLSearchParams(body)), type: req.headers["content-type"],
          accept: req.headers.accept, origin: req.headers.origin, fetchSite: req.headers["sec-fetch-site"] });
        res.statusCode = actionStatus;
        if (actionStatus === 200 && req.headers.cookie) alerts.push({ item_id: "item_2", email: "rejected-action-control@example.test", target_minor: 125 });
      } else res.statusCode = req.url.endsWith("/item_missing") ? 404 : 403;
      res.end(); return;
    }
    if (req.url === "/state") {
      res.setHeader("content-type", "application/json");
      res.end(JSON.stringify({ alerts: req.headers.cookie ? alerts : [] })); return;
    }
    res.setHeader("content-type", "text/html");
    res.setHeader("set-cookie", "session=proof; Path=/");
    res.end(`<!doctype html><section class="marketplace__alert">
      <form method="post" action="${path}" data-leptos-alert-action="${endpoint}">
        <input type="hidden" name="tag" value="fr-FR"><input type="hidden" name="item_id" value="item_2">
        <input name="email"><input name="target_price"><button type="submit">Notify me</button>
      </form></section>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const base = `http://127.0.0.1:${server.address().port}`, context = await browser.newContext(), page = await context.newPage();
    await page.goto(base + path);
    const missingBaseline = await mutationProbes({ app: "leptos", browser, context, page, base, profile, readback: { path: "/state" } });
    assert.deepEqual(missingBaseline.failures, ["Mutation baseline differs from independently observed accepted store"]);
    assert.deepEqual(missingBaseline.attempts, []);
    assert.equal(posts, 0);
    for (actionStatus of [200, 422, 403]) {
      alerts.splice(0, alerts.length, accepted);
      requests.length = 0;
      const probes = await mutationProbes({ app: "leptos", browser, context, page, base, profile, readback: { path: "/state" } });
      assert.deepEqual(probes.attempts.map((r) => r.status), [403, 403, 404, actionStatus, actionStatus]);
      assert.equal(probes.failures.length, actionStatus === 403 ? 0 : 2);
      assert.equal(leptosActionProbesProved(probes, profile), actionStatus === 403);
      assert.equal(alerts.length, actionStatus === 200 ? 3 : 1);
      const headers = { body: { tag: "fr-FR", item_id: "item_2", email: "rejected-action-control@example.test", target_price: "1,25" },
        type: "application/x-www-form-urlencoded", accept: "application/json" };
      assert.deepEqual(requests, [{ ...headers, origin: "https://attacker.invalid", fetchSite: undefined },
        { ...headers, origin: base, fetchSite: "cross-site" }]);
      if (actionStatus === 403) for (const mutate of [
        (m) => { m.attempts.pop(); },
        (m) => { m.attempts[3].path = path; },
        (m) => { m.attempts[3].payloadSha256 = "a".repeat(64); },
        (m) => { m.attempts[3].readback.startedAt = m.attempts[3].response.startedAt - 1; },
        (m) => { m.attempts[4].response.finishedAt = m.attempts[4].readback.startedAt + 1; },
        (m) => { m.attempts[4].response.startedAt = m.attempts[3].readback.finishedAt - 1; },
        (m) => { m.attempts[3].readback.alerts.push({ item_id: "item_2", email: "rejected-action-control@example.test", target_minor: 125 }); },
      ]) {
        const saved = structuredClone(probes); mutate(saved);
        assert.equal(leptosActionProbesProved(saved, profile), false);
      }
    }
    await page.locator("form").evaluate((f) => f.removeAttribute("data-leptos-alert-action"));
    const missing = await mutationProbes({ app: "leptos", browser, context, page, base, profile, readback: { path: "/state" } });
    assert.deepEqual(missing.attempts.map((r) => r.status), [403, 403, 404]);
    assert.equal(missing.failures.length, 1);
    const unenhanced = await mutationProbes({ app: "leptos", browser, context, page, base, profile: { ...profile, js: false }, readback: { path: "/state" } });
    assert.deepEqual(unenhanced.attempts.map((r) => r.status), [403, 403, 404]);
    assert.deepEqual(unenhanced.failures, []);
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("source-labelled JavaScript cannot supply a native Wasm write initiator", async () => {
  const endpoint = "/api/marketplace-alert", item = "/marketplace/fr-FR/item_2";
  const server = createServer((req, res) => {
    if (req.url === "/pkg/item_page.wasm") {
      res.setHeader("content-type", "application/wasm");
      res.end(Buffer.from("0061736d01000000", "hex")); return;
    }
    if (req.url === endpoint) { assert.equal(req.method, "POST"); req.resume(); res.end("ok"); return; }
    res.setHeader("content-type", "text/html"); res.end("<!doctype html><title>Source label control</title>");
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const page = await browser.newPage(), cdp = await page.context().newCDPSession(page);
    const lifecycle = new PlatformLifecycle(cdp, null, { javaScriptEnabled: true, leptosWrites: true });
    const origin = `http://127.0.0.1:${server.address().port}`, raw = [], parsed = [];
    cdp.on("Network.requestWillBeSent", (e) => { if (e.request.method === "POST") raw.push(e); });
    cdp.on("Debugger.scriptParsed", (e) => { if (e.hasSourceURL) parsed.push(e); });
    await lifecycle.enable(); await lifecycle.enableDomains();
    await page.goto(origin + item);
    await page.evaluate(async ({ origin, endpoint }) => {
      // Download valid Wasm but deliberately never compile or execute it.
      await (await fetch("/pkg/item_page.wasm")).arrayBuffer();
      const label = (path) => "\n//# sourceURL=" + origin + path;
      (0, eval)(`globalThis.gluedFetch = function __wbg_fetch_8d9b732df7467c44() {
        return fetch(${JSON.stringify(endpoint)}, { method: 'POST', body: 'a=b' });
      };
      globalThis.gluedAction = function c() { return globalThis.fakeWasm(); };` + label("/pkg/item_page.js"));
      (0, eval)(`globalThis.fakeWasm = function $wasm_bindgen_example___convert__closures_____invoke_example() {
        return $func252();
      }; function $func252() { return globalThis.gluedFetch(); }` + label("/pkg/item_page.wasm"));
      return (await globalThis.gluedAction()).text();
    }, { origin, endpoint });
    assert.equal(raw.length, 1);
    const [glue, wasm, bridge, back] = raw[0].initiator.stack.callFrames;
    assert.deepEqual([glue.functionName, wasm.functionName, bridge.functionName, back.functionName],
      ["__wbg_fetch_8d9b732df7467c44", "$func252", "$wasm_bindgen_example___convert__closures_____invoke_example", "c"]);
    assert.equal(glue.url, origin + "/pkg/item_page.js");
    assert.equal(wasm.url, origin + "/pkg/item_page.wasm");
    assert.equal(parsed.find((s) => s.scriptId === wasm.scriptId).scriptLanguage, "JavaScript");
    assert.ok(lifecycle.events.some((e) => e.event === "Network.responseReceived" && e.mime === "application/wasm" && e.status === 200));
    const [post] = lifecycle.events.filter((e) => e.event === "Network.requestWillBeSent" && e.method === "POST");
    assert.equal(post?.initiator.type, "script");
    assert.equal(post.leptosInitiator, undefined);
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("Single Fetch action and loader envelopes are distinct and malformed shapes stay unresolved", () => {
  assert.equal(singleFetchData(action, "POST").kind, "action");
  assert.deepEqual(singleFetchData(loader, "GET").routes, ["routes/marketplace"]);
  for (const [body, method] of [[action, "GET"], [loader, "POST"], [action, "PUT"], ["bad", "POST"], ["{}", "POST"],
    ['[{"_1":999},"data"]', "POST"], ['[{"plain":2},"data",{}]', "POST"], ['[{"_1":2},"data",null]', "POST"],
    ['[{"_1":2},"unrelated",{"_3":4},"data",{}]', "GET"]]) assert.equal(singleFetchData(body, method), null);
});

test("native handler source is hashed even in failure-page and independent-parser observations", () => {
  const native = { form: { router: { handlerSource: "()=>SECRET", componentSource: "()=>PRIVATE" } } };
  sanitizeNative(native); assert.equal(native.form.router.handlerSha256.length, 64);
  assert.ok(!JSON.stringify(native).includes("SECRET")); assert.ok(!JSON.stringify(native).includes("PRIVATE"));
  const once = structuredClone(native); assert.deepEqual(sanitizeNative(native), once);
  assert.deepEqual(sanitizeNative({ form: null }), { form: null });
});

test("RR physical paths map only through mounted native Form and observed successful Single Fetch", () => {
  assert.equal(writeDestination(post, env), form.action);
  for (const patch of [{ path: "/marketplace/fr-FR/item_1.data" }, { path: "/marketplace/en-US/item_2.data" }, { path: form.action }, { resource: "document" },
    { type: "application/json" }, { transport: "document" }, { failure: "net::ERR_ABORTED" }, { completed: false }, { status: 500 }, { nativeData: null }, { nativeData: singleFetchData(loader, "GET") }]) {
    const changed = { ...post, ...patch }; assert.equal(writeDestination(changed, env), changed.path);
  }
  for (const patch of [{ js: false }, { architecture: "next-pages" }, { app: "nextjs" }, { form: { ...form, router: null } },
    { form: { ...form, enhancement: { path: form.action, transport: "fetch" } } }]) assert.equal(writeDestination(post, { ...env, ...patch }), post.path);
  const get = { ...post, method: "GET", nativeData: singleFetchData(loader, "GET"), input: null };
  assert.equal(navigationDestination(get, env), form.action);
  assert.equal(navigationDestination(get, { ...env, form: { ...form, router: { ...form.router, routes: ["routes/unrelated"] } } }), get.path);
  const raw = { architecture: "react-router", environment: { js: true }, steps: [{ requests: [{ ...post, nativeProtocol: { framework: "react-router", form } }] }] };
  const normalized = normalizeReactRouterCase(structuredClone(raw));
  assert.equal(normalized.steps[0].requests[0].path, form.action); assert.equal(raw.steps[0].requests[0].path, post.path);
  assert.deepEqual(Object.keys(normalized.steps[0].requests[0]).sort(), ["id", "method", "path", "status", "transport", "input", "components"].sort());
  for (const patch of [{ failure: "net::ERR_ABORTED" }, { completed: false }]) {
    const failed = structuredClone(raw); Object.assign(failed.steps[0].requests[0], patch);
    assert.throws(() => normalizeReactRouterCase(failed), /cannot be normalized into success/);
  }
});

test("scoped endpoint reader resolves native template syntax without evaluation or guessed routes", () => {
  const source = parseNativeFunction('async e=>rpc(`/api/marketplace/${encodeURIComponent(String(route.params.id))}`,{method:`POST`})');
  let call;
  const visit = (node) => { if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "rpc") call = node; ts.forEachChild(node, visit); }; visit(source);
  const variables = new Map([["route", { params: { id: "item_2", locale: "fr-FR" } }]]);
  const value = resolveNativeURL(call.arguments[0], variables);
  assert.equal(value, "/api/marketplace/item_2"); assert.equal(resolveNativeURL(call.arguments[0], new Map()), undefined);
  assert.equal(parseNativeFunction("not valid source"), null);
  const base = "http://local", action = "/marketplace/fr-FR/item_2";
  assert.equal(scopedDestination("nuxt", value, base, action), value);
  for (const wrong of ["https://attacker.invalid" + value, "/api/marketplace/item_1", value + "?token=SECRET", "http://user:SECRET@local" + value, "http://["]) assert.equal(scopedDestination("nuxt", wrong, base, action), null);
  const nativeURL = "/_serverFn/" + "a".repeat(64);
  assert.equal(scopedDestination("tanstack-start", nativeURL, base, action), nativeURL);
  for (const wrong of ["/_serverFn/invented", nativeURL + "?token=SECRET", "https://attacker.invalid" + nativeURL]) assert.equal(scopedDestination("tanstack-start", wrong, base, action), null);
});

test("native cancellation classification requires canceled GET, replaced loader, committed frame and observed HTTP", () => {
  const request = { method: "GET", kind: "Fetch", frame: "main", loader: "old", at: 1, failed: { at: 3, canceled: true, errorText: "net::ERR_ABORTED" } };
  const document = { method: "GET", kind: "Document", frame: "main", loader: "new", at: 2, status: 404, path: "/missing" };
  const frames = [{ frame: "main", loader: "new" }];
  assert.equal(classifyCancellation(request, [document], frames).classification, "native-document-replacement-cancellation");
  for (const patch of [{ frame: "other" }, { loader: "old" }, { status: null }, { at: 4 }]) assert.equal(classifyCancellation(request, [{ ...document, ...patch }], frames).classification, "native-request-cancellation");
  assert.equal(classifyCancellation(request, [document], []).classification, "native-request-cancellation");
  assert.equal(classifyCancellation({ ...request, method: "POST" }, [document], frames).classification, "critical-request-cancellation");
  assert.equal(classifyCancellation({ ...request, kind: "Document" }, [document], frames).classification, "critical-request-cancellation");
  assert.equal(classifyCancellation({ ...request, failed: { ...request.failed, canceled: false } }, [document], frames).classification, "network-failure");
  assert.equal(classifyCancellation(request, [document, document], frames).classification, "native-request-cancellation");
});

test("CDP annotations retain abort failures and null bytes, and refuse ambiguous request pairing", () => {
  const cdp = new EventEmitter(), audit = new NativeNetworkAudit(cdp, () => ({ url: "http://local/prefetch", startTime: 1000 }));
  const request = (id) => ({ requestId: id, request: { url: "http://local/prefetch", method: "GET" }, timestamp: 1, wallTime: 1, frameId: "main", loaderId: "old", type: "Fetch" });
  cdp.emit("Network.requestWillBeSent", request("one"));
  cdp.emit("Network.loadingFailed", { requestId: "one", timestamp: 3, canceled: true, errorText: "net::ERR_ABORTED" });
  cdp.emit("Network.requestWillBeSent", { ...request("doc"), request: { url: "http://local/missing?token=SECRET", method: "GET" }, timestamp: 2, wallTime: 2, loaderId: "new", type: "Document" });
  cdp.emit("Network.responseReceived", { requestId: "doc", response: { status: 404 } });
  cdp.emit("Page.frameNavigated", { frame: { id: "main", loaderId: "new", url: "http://local/missing?token=SECRET" } });
  const row = { id: "browser", path: "/prefetch", method: "GET", failure: "net::ERR_ABORTED", completed: false, bytes: null };
  audit.annotate([row]); assert.equal(row.cancellation.classification, "native-document-replacement-cancellation");
  assert.equal(row.failure, "net::ERR_ABORTED"); assert.equal(row.completed, false); assert.equal(row.bytes, null);
  assert.ok(!JSON.stringify(row).includes("SECRET"));
  audit.identity = () => ({ url: "http://local/prefetch", startTime: 1004 });
  audit.annotate([row]); assert.equal(row.cancellation.classification, "native-document-replacement-cancellation");
  audit.identity = () => ({ url: "http://local/prefetch", startTime: 1000 });
  cdp.emit("Network.requestWillBeSent", request("ambiguous")); audit.annotate([row]);
  assert.equal(row.cancellation.classification, "unmatched-native-failure"); assert.equal(row.cancellation.matches, 2);
});

test("completion waits for the observed POST, not an interim semantic change, and never hides failures", async () => {
  const page = new EventEmitter(), network = observeNetwork(page);
  let settled = false;
  const waiting = network.settle(0, performance.now() + 1000, true).then(() => { settled = true; });
  await new Promise((resolve) => setImmediate(resolve)); assert.equal(settled, false);
  const request = { url: () => "http://local/api/marketplace/item_1", method: () => "POST", resourceType: () => "fetch",
    headers: () => ({ "content-type": "application/x-www-form-urlencoded" }), isNavigationRequest: () => false,
    postData: () => "email=a%40b.test&target_price=1.25", failure: () => ({ errorText: "net::ERR_ABORTED" }) };
  page.emit("request", request);
  await new Promise((resolve) => setImmediate(resolve)); assert.equal(settled, false);
  page.emit("requestfailed", request); await waiting;
  assert.equal(network.rows[0].failure, "net::ERR_ABORTED"); assert.equal(network.rows[0].completed, false);
  assert.equal(network.rows[0].bytes, null);
  await assert.rejects(network.settle(1, performance.now() + 10, true), /completion not observed/);
});
