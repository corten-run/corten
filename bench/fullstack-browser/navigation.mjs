import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { nativeOriginId } from "./cancellations.mjs";
import { validateBindingClockPhase } from "./binding-window.mjs";

export const astroClientRouterPath = "/_astro/ClientRouter.astro_astro_type_script_index_0_lang.DEtyyQH2.js";
export const astroClientRouterSha256 = "66a6c95bd79142c05edb86db0c10b4306d2e7549985150be120c005b47e41865";
export const replacementHome = "/?marketplace-cleanup=1";

export function replacementHomeURL(value) {
  const url = URL.parse(value);
  return url?.protocol === "http:" && url.hostname === "127.0.0.1" && url.href === url.origin + replacementHome;
}

export const svelteKitDataType = (type) => typeof type === "string" && /^application\/json(?:\s*;|$)/i.test(type);
export const svelteKitDataLimit = 512 * 1024;
export function svelteKitDataProof(data, bytes) {
  return Number.isSafeInteger(bytes) && bytes > 0 && bytes <= svelteKitDataLimit
    && data?.framework === "sveltekit" && data.type === "data"
    && Object.keys(data).length === 3 && ["framework", "type", "nodes"].every((key) => Object.hasOwn(data, key))
    && Array.isArray(data.nodes) && data.nodes.length <= 16 && data.nodes.includes("data")
    && data.nodes.every((node) => node === null || node === "data" || node === "skip");
}

// Physical URLs remain in the ledger. Only observed native router requests get
// a logical destination; this never turns a document/fetch into a router request.
export function navigationDestination(request, { app, architecture, js, form }) {
  if (!js || request.method !== "GET" || request.transport !== "router" || request.status !== 200 || request.failure) return request.path;
  if (app === "nextjs" && architecture === "next-pages") {
    const match = /^\/_next\/data\/([^/]+)(\/marketplace\/[^/]+\/item_[1-9]\d*)\.json$/.exec(request.path);
    if (match && ![".", ".."].includes(match[1])) return match[2];
  }
  if (app === "sveltekit" && architecture === "sveltekit" && request.resource === "fetch"
    && svelteKitDataType(request.type)) {
    const match = /^(\/marketplace\/(?:en-US|fr-FR|de-DE)\/item_[1-9]\d*)\/__data\.json$/.exec(request.path);
    if (match && svelteKitDataProof(request.nativeData, request.bytes?.decodedBody)) return match[1];
  }
  if (app === "react-router" && architecture === "react-router" && routerProof(request, form, "loader")) {
    const match = /^(\/marketplace\/(?:en-US|fr-FR|de-DE)\/item_[1-9]\d*)\.data$/.exec(request.path);
    if (match) return match[1];
  }
  return request.path;
}

export function singleFetchData(body, method) {
  try {
    const pool = JSON.parse(body.toString("utf8").split("\n", 1)[0]);
    const keys = (value) => value && typeof value === "object" && !Array.isArray(value) && Object.keys(value).length
      && Object.keys(value).every((key) => /^_\d+$/.test(key) && typeof pool[Number(key.slice(1))] === "string")
      ? Object.keys(value).map((key) => pool[Number(key.slice(1))]) : null;
    if (!Array.isArray(pool)) return null;
    const root = keys(pool[0]);
    if (!root || new Set(root).size !== root.length) return null;
    if (method === "POST" && root.length === 1 && root[0] === "data" && keys(pool[Object.values(pool[0])[0]])) return { framework: "react-router", type: "single-fetch", kind: "action", routes: [] };
    if (method !== "GET" || !root.every((key) => key === "root" || /^routes\/[\w./$-]+$/.test(key))) return null;
    if (!Object.values(pool[0]).every((index) => Number.isInteger(index) && keys(pool[index])?.some((key) => ["data", "error"].includes(key)))) return null;
    return { framework: "react-router", type: "single-fetch", kind: "loader", routes: root };
  } catch { return null; }
}
function routerProof(request, form, kind) {
  return form?.router?.basis === "mounted-react-router-Form" && request.resource === "fetch" && /^text\/x-script\b/.test(request.type ?? "")
    && request.nativeData?.framework === "react-router" && request.nativeData.type === "single-fetch" && request.nativeData.kind === kind
    && (kind === "action" || request.nativeData.routes.length > 0 && request.nativeData.routes.every((id) => form.router.routes.includes(id)));
}

// Exact emitted Nuxt 4.6.4 functions, checked by the pinned production Chromium
// control. Unknown builds need a new control, not a looser search for POSTs.
// The locked Nuxt 4.6.4 client build; the Chromium production control checks these pins.
export const nuxtSubmitCode = Object.freeze({
  listener: "0fff3ce9cb5f78597838c1a9912bdf9d1ac3fbcddae1bc39c365934bba758d1b",
  helper: "a6cb7563eb335c8f40baa42853e86ddd9be717b0aa97fa4f07ab4d4870ce3e6c",
  request: "02975e62bb1c8976ac4521964f86fa99e6ff5b65cf736cee04dd27e5dcf33ada",
  raw: "6fe11f51d8d4937184b8521c2b046b664ca00a5c9f9d7f71dbf944a6ddcc7505",
  forward: "e25487021c45ff888f17318bd0214ae6dc1cd62cc74a0ea2fc1da94e9d8e3396",
  receiver: "Lu",
});
export const nuxtSubmitBasis = "mounted-nuxt-native-submit";
export const nuxtSubmitMissing = "Nuxt JavaScript write lacks a matching mounted native submit receipt and fetch";

export function nuxtWriteEndpoint(form, request, action) {
  const { enhancement, bindingObservation } = form ?? {};
  if (form?.method !== "POST" || form.action !== action || typeof action !== "string") return null;
  const item = /^\/marketplace\/(?:en-US|fr-FR|de-DE)\/(item_[1-9]\d*)$/.exec(action)?.[1];
  if (!item) return null;
  const path = `/api/marketplace/${item}`;
  if (enhancement?.path !== path || enhancement.transport !== "fetch" || enhancement.basis !== nuxtSubmitBasis
    || enhancement.requestFunctionSha256 !== nuxtSubmitCode.request || bindingObservation?.reason !== null
    || enhancement.rawFunctionSha256 !== nuxtSubmitCode.raw || enhancement.forwardFunctionSha256 !== nuxtSubmitCode.forward
    || typeof enhancement.endpointSha256 !== "string" || !/^[a-f0-9]{64}$/.test(enhancement.endpointSha256)
    || enhancement.endpointSha256 !== request?.urlSha256
    || request?.method !== "POST" || request.path !== path || !request.query || typeof request.query !== "object"
    || Array.isArray(request.query) || Object.keys(request.query).length !== 0 || request.transport !== "fetch"
    || request.resource !== "fetch" || request.completed !== true || request.failure !== null || request.captureError !== undefined) return null;
  const bounded = (trace) => Array.isArray(trace) && trace.length === 2
    && Object.keys(trace[0] ?? {}).length === 2 && trace[0]?.depth === 0 && trace[0].sha256 === nuxtSubmitCode.listener
    && Object.keys(trace[1] ?? {}).length === 3 && trace[1]?.depth === 1 && trace[1].sha256 === nuxtSubmitCode.helper
    && trace[1].parentSha256 === nuxtSubmitCode.listener;
  return bounded(enhancement.trace) && bounded(bindingObservation.trace) ? path : null;
}

export function nuxtBindingReceiptSha256(form) {
  return createHash("sha256").update(JSON.stringify([form?.enhancement, form?.bindingObservation])).digest("hex");
}

// The scoped inspector reads a particular mounted node in a native unique
// context. A matching endpoint on another visit is not proof of this submit.
export function nuxtActionWriteEndpoint(row, request, evidence, caseKey) {
  const path = nuxtWriteEndpoint(row.formBefore, request, row.action.path);
  const w = row.bindingWindow, j = evidence.platformLifecycle;
  if (!path || !w?.native || !w.resources || !j || row.formBefore.bindingObservation.window !== w.id
    || w.nuxtReceiptSha256 !== nuxtBindingReceiptSha256(row.formBefore)) return null;
  const { frame, loader, context, uniqueId } = w.native;
  const after = j.events.find((e) => e.event === "native-clock-sample" && e.phase === `binding-${w.id}-after-native-clock`);
  if (!after || !validateBindingClockPhase(after, evidence, caseKey)
    || !frame || frame !== j.target?.target || !loader || !Number.isFinite(w.native.observedAt) || w.native.observedAt > w.resources.at
    || row.resourcesAtDOM?.realm !== w.resources.realm || row.resourcesAtDOM?.scope !== w.resources.scope) return null;
  const commit = j.events.findLast((e) => e.event === "Page.frameNavigated" && e.frame === frame && e.receivedAt <= w.startedAt);
  if (commit?.loader !== loader || commit.parent !== null || commit.receivedAt > w.native.observedAt) return null;
  const dispatches = j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.method === "POST"
    && e.receivedAt >= row.dispatchStartedAt && e.receivedAt <= row.resourcesAtDOM.at);
  const d = dispatches[0];
  if (dispatches.length !== 1 || d.type !== "Fetch" || d.frame !== frame || d.loader !== loader
    || d.path !== path || d.urlSha256 !== request.urlSha256 || d.redirectStatus !== null || !(d.at > after.at)
    || d.document?.path !== row.action.path || d.sameDocumentOrigin !== true
    || j.events.some((e) => e.receivedAt >= w.native.observedAt && e.receivedAt <= d.receivedAt
      && (e.event === "Runtime.executionContextDestroyed" && (e.context === context || e.uniqueId === uniqueId)
        || e.event === "Runtime.executionContextsCleared" || e.frame === frame
          && (e.event === "Page.frameDetached" || e.event === "Page.frameNavigated" && e.loader !== loader
            || e.event === "Runtime.executionContextCreated" && e.default && e.uniqueId !== uniqueId)))) return null;
  return path;
}

export const leptosWriteMissing = "Leptos JavaScript write lacks a matching native form submit and server-action fetch";
export const leptosActionPath = "/api/marketplace-alert";
export const fallbackProbeKinds = ["cross-site-origin", "cross-site-fetch-metadata", "no-record"];
export const leptosActionProbeKinds = ["leptos-action-cross-site-origin", "leptos-action-cross-site-fetch-metadata"];
export const mutationProbeInput = (profile) => ({ email: `rejected-${profile.key}@example.test`,
  target_price: profile.steps.find((step) => step.kind === "accepted-write").input.target_price });
export const leptosActionProbeBody = (profile, input) => new URLSearchParams({
  tag: profile.locale, item_id: profile.steps.at(-1).itemId, ...input,
}).toString();
export function expectedMutationBaseline(profile) {
  const accepted = profile.steps.find((step) => step.kind === "accepted-write");
  return [{ item_id: accepted.itemId, email: accepted.input.email, target_minor: 125 }];
}

export function leptosActionProbesProved(evidence, profile) {
  const attempts = evidence?.attempts;
  if (!Array.isArray(evidence?.failures) || evidence.failures.length || !Array.isArray(attempts)
    || attempts.length !== fallbackProbeKinds.length + leptosActionProbeKinds.length
    || !fallbackProbeKinds.every((kind, i) => attempts[i]?.kind === kind)
    || evidence.before?.outcome !== "read" || !isDeepStrictEqual(evidence.before.alerts, expectedMutationBaseline(profile))) return false;
  const input = mutationProbeInput(profile), payloadSha256 = urlDigest(leptosActionProbeBody(profile, input));
  const ordered = (...times) => times.every((at, i) => Number.isSafeInteger(at) && at > 0 && (!i || times[i - 1] <= at));
  return leptosActionProbeKinds.every((kind, i) => {
    const row = attempts[fallbackProbeKinds.length + i];
    const previousRead = i === 0 ? evidence.before : attempts[fallbackProbeKinds.length + i - 1].readback;
    return row?.kind === kind && row.path === leptosActionPath && row.method === "POST" && row.status === 403 && row.failure === null
      && row.payloadSha256 === payloadSha256 && row.input?.email === input.email && row.input.target_price === input.target_price
      && row.readback?.outcome === "read" && isDeepStrictEqual(row.readback.alerts, evidence.before.alerts)
      && ordered(previousRead.startedAt, previousRead.finishedAt, row.response?.startedAt, row.response?.finishedAt, row.readback.startedAt, row.readback.finishedAt);
  });
}

const leptosItemPath = /^\/marketplace\/(en-US|fr-FR|de-DE)\/(item_[1-9]\d*)$/;
const leptosFields = ["tag", "item_id", "email", "target_price"];
const leptosFieldsHash = (values) => createHash("sha256").update(JSON.stringify(values)).digest("hex");
const leptosClient = "/pkg/item_page.js", leptosWasm = "/pkg/item_page.wasm";
const scriptId = (id) => typeof id === "string" && /^\d{1,16}$/.test(id);
const hash = (value) => typeof value === "string" && /^[a-f0-9]{64}$/.test(value);

// These are Debugger.scriptParsed rows from the page's main-world context,
// not labels obtained from an initiator's stack.
export function leptosAssetScript(script, context) {
  const url = URL.parse(script.url);
  if (!url || url.protocol !== "http:" || url.hostname !== "127.0.0.1" || url.username || url.password || url.search || url.hash
    || !scriptId(script.scriptId) || !context?.live || context.default !== true || script.executionContextId !== context.context
    || script.hasSourceURL !== false) return null;
  const kind = url.pathname === leptosClient && script.scriptLanguage === "JavaScript" && script.isModule === true ? "glue"
    : url.pathname === leptosWasm && script.scriptLanguage === "WebAssembly" ? "wasm" : null;
  return kind && { kind, script: script.scriptId, context: context.context, uniqueId: context.uniqueId, frame: context.frame, url: url.href };
}

function distinctLeptosScripts(glue, wasm) {
  return glue?.kind === "glue" && wasm?.kind === "wasm" && scriptId(glue.script) && scriptId(wasm.script) && glue.script !== wasm.script
    && Number.isSafeInteger(glue.context) && glue.context > 0 && glue.context === wasm.context
    && typeof glue.uniqueId === "string" && glue.uniqueId.length > 0 && glue.uniqueId === wasm.uniqueId
    && typeof glue.frame === "string" && glue.frame.length > 0 && glue.frame === wasm.frame;
}
const urlDigest = (url) => createHash("sha256").update(url).digest("hex");

// The native Network event already carries the synchronous initiator stack.
// Keep only the two script IDs and URL digests, not names or URLs from the stack.
export function leptosWasmInitiator(event, scripts) {
  try {
    if (event.request.method !== "POST" || event.type !== "Fetch" || event.initiator?.type !== "script") return null;
    const endpoint = new URL(event.request.url), document = new URL(event.documentURL);
    if (endpoint.pathname !== "/api/marketplace-alert" || endpoint.origin !== document.origin) return null;
    const raw = event.initiator.stack?.callFrames;
    if (!Array.isArray(raw) || raw.length < 4 || raw.length > 64) return null;
    // installResourceObserver wraps fetch. Chromium reports that anonymous
    // harness frame just above the native caller; never search deeper.
    const frames = raw[0]?.url === "" && raw[0]?.functionName === "globalThis.fetch" ? raw.slice(1) : raw;
    if (frames.length < 4) return null;
    const [glue, wasm] = frames;
    const expected = (path) => new URL(path, document).href;
    if (glue.url !== expected(leptosClient) || !/^__wbg_fetch_[a-f0-9]{16}$/.test(glue.functionName)
      || wasm.url !== expected(leptosWasm) || !/^\$func\d+$/.test(wasm.functionName)
      || !glue.scriptId || !wasm.scriptId || glue.scriptId === wasm.scriptId) return null;
    const back = frames.findIndex((frame, i) => i > 1 && (frame.scriptId !== wasm.scriptId || frame.url !== wasm.url));
    if (back < 3 || frames[back].scriptId !== glue.scriptId || frames[back].url !== glue.url
      || !/^\$wasm_bindgen_.*___convert__closures_____invoke_/.test(frames[back - 1].functionName)) return null;
    const glueScript = scripts?.get(glue.scriptId), wasmScript = scripts?.get(wasm.scriptId);
    const glueSha256 = urlDigest(glue.url), wasmSha256 = urlDigest(wasm.url);
    if (!distinctLeptosScripts(glueScript, wasmScript) || glueScript.frame !== event.frameId
      || glueScript.urlSha256 !== glueSha256 || wasmScript.urlSha256 !== wasmSha256) return null;
    return { glue: glue.scriptId, wasm: wasm.scriptId, glueSha256, wasmSha256 };
  } catch { return null; }
}

export function leptosPayloadSha256(request) {
  const type = request.headers()["content-type"] ?? "";
  const body = request.postData();
  if (request.method() !== "POST" || !/^application\/x-www-form-urlencoded\s*(?:;|$)/i.test(type)
    || typeof body !== "string" || Buffer.byteLength(body) > 4096) return null;
  const fields = new URLSearchParams(body);
  if (fields.size !== leptosFields.length || !leptosFields.every((name) => fields.getAll(name).length === 1)) return null;
  return leptosFieldsHash(leptosFields.map((name) => fields.get(name)));
}

function leptosFormPath(form) {
  if (form?.method !== "POST" || typeof form.action !== "string"
    || !leptosItemPath.test(form.action)
    || form.leptosAction !== leptosActionPath) return null;
  return form.leptosAction;
}

export function leptosFormEnhancement(form, pageURL) {
  const path = leptosFormPath(form), page = URL.parse(pageURL);
  if (!path || !page || page.protocol !== "http:" || page.hostname !== "127.0.0.1" || page.username || page.password
    || page.pathname !== form.action) return null;
  return { path, transport: "fetch", port: Number(page.port || "80"),
    documentSha256: createHash("sha256").update(page.href).digest("hex") };
}

export function leptosWriteEndpoint(row, request, action, evidence, journal = evidence?.platformLifecycle) {
  const { formBefore: form, leptosSubmit: submit } = row;
  const path = leptosFormPath(form), port = form?.enhancement?.port;
  const item = typeof action?.path === "string" && leptosItemPath.exec(action.path);
  if (!path || !item || form.action !== action.path || form.enhancement?.path !== path
    || !Number.isInteger(port) || port < 1 || port > 65535
    || form.enhancement.transport !== "fetch" || request?.method !== "POST"
    || request.path !== path || request.transport !== "fetch" || request.resource !== "fetch"
    || !request.query || typeof request.query !== "object" || Array.isArray(request.query) || Object.keys(request.query).length
    || request.completed !== true || request.failure !== null || request.captureError !== undefined) return null;
  const { documentSha256, formNode, formActionSha256 } = form.enhancement;
  const input = action.input;
  if (!hash(documentSha256) || !hash(formActionSha256)
    || typeof formNode !== "string" || !/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(formNode)
    || submit?.formNode !== formNode || submit.formActionSha256 !== formActionSha256
    || submit.method !== form.method || submit.endpoint !== path
    || submit?.documentSha256 !== documentSha256 || submit.prevented !== true || submit.preventionBasis !== "window-bubble"
    || request.leptos?.documentSha256 !== documentSha256
    || !Number.isFinite(submit.at) || submit.at <= 0 || !Number.isFinite(request.leptos.at) || request.leptos.at < submit.at
    || typeof input?.email !== "string" || typeof input?.target_price !== "string"
    || request.leptos.payloadSha256 !== leptosFieldsHash([item[1], item[2], input.email, input.target_price])) return null;
  // The form's port is only a candidate until the earlier, independent document GET confirms it.
  const initial = evidence?.steps?.[0], firstPath = initial?.action?.path;
  if (initial?.action?.kind !== "initial" || typeof firstPath !== "string" || !Array.isArray(initial.requests)
    || !leptosItemPath.test(firstPath)) return null;
  const base = `http://127.0.0.1:${port}`;
  const urlHash = (pathname) => urlDigest(new URL(pathname, base).href);
  const documents = initial.requests.filter((r) => r && r.method === "GET" && r.resource === "document" && r.path === firstPath);
  const [document] = documents;
  if (documents.length !== 1 || document.status !== 200 || document.completed !== true || document.failure !== null
    || document.captureError !== undefined || document.urlSha256 !== urlHash(firstPath)) return null;
  // The write procedure resets filters before all three submits. Leptos still
  // renders explicit default seller and sort parameters in its HTML action.
  if (!action.query || Array.isArray(action.query) || typeof action.query !== "object" || Object.keys(action.query).length
    || documentSha256 !== urlHash(action.path) || formActionSha256 !== urlHash(action.path + "?seller=&sort=asc")) return null;
  if (request.urlSha256 !== urlHash(path)) return null;
  if (evidence.steps.filter((step) => step.formBefore?.enhancement?.formNode === formNode).length !== 1) return null;
  const before = evidence.steps[evidence.steps.indexOf(row) - 1];
  const { dispatchStartedAt: start, timing } = row, end = start + timing?.settledObservedMs;
  const origin = evidence.clock?.timeOrigin, caseStart = evidence.clock?.startedAt;
  const within = (at, from, to) => Number.isFinite(at) && Number.isFinite(from) && Number.isFinite(to) && from <= at && at <= to;
  if (!before?.dom?.observer || ![origin, caseStart, row.at, timing?.settledObservedMs].every(Number.isFinite)
    || !within(start, caseStart + row.at, end) || !within(end, start, row.resourcesAtDOM?.at)
    || !Array.isArray(journal?.documents) || !Array.isArray(journal?.events)
    || !within(submit.at, origin + start, origin + end) || !within(request.leptos.at, submit.at, origin + end)) return null;
  const docs = journal.documents.filter((d) => d.observer === before.dom.observer);
  const d = docs[0];
  if (docs.length !== 1 || d.path !== action.path || d.frame !== journal.target?.target || !d.loader
    || d.identityObservation?.documentSha256 !== documentSha256 || !within(d.identityObservation.finishedAt, d.observedAt, start)) return null;
  const events = journal.events;
  const dispatches = events.filter((e) => e.event === "Network.requestWillBeSent" && e.method === "POST" && within(e.receivedAt, start, end));
  const [post] = dispatches;
  if (dispatches.length !== 1
    || post.frame !== d.frame || post.loader !== d.loader || post.type !== "Fetch" || post.redirectStatus !== null
    || post.sameDocumentOrigin !== true || post.document?.urlSha256 !== documentSha256 || post.urlSha256 !== request.urlSha256
    || post.initiator?.type !== "script"
    || !within(post.wall, submit.at, origin + end) || post.wall === submit.at
    || post.leptosInitiator?.glueSha256 !== urlHash(leptosClient) || post.leptosInitiator.wasmSha256 !== urlHash(leptosWasm)) return null;
  // Both stack assets must actually have loaded in this document, not just be
  // source labels on unrelated JavaScript. The POST must also finish there.
  const finished = (r, status, deadline) => {
    if (r.redirectStatus !== null || r.redirectResponse != null
      || events.filter((e) => e.request === r.request && e.event === r.event).length !== 1) return null;
    const responses = events.filter((e) => e.request === r.request && e.event === "Network.responseReceived");
    const terminals = events.filter((e) => e.request === r.request && ["Network.loadingFinished", "Network.loadingFailed"].includes(e.event));
    const [response] = responses, [terminal] = terminals;
    const { requestTime, receiveHeadersEnd } = response?.timing ?? {};
    const headersAt = requestTime + receiveHeadersEnd / 1000;
    return responses.length === 1 && response.status === status && response.frame === r.frame && response.loader === r.loader
      && terminals.length === 1 && terminal.event === "Network.loadingFinished"
      // The response notification can be timestamped after transfer completion.
      && within(r.at, 0, requestTime) && within(receiveHeadersEnd, 0, Number.MAX_VALUE)
      && within(headersAt, requestTime, response.at) && within(headersAt, requestTime, terminal.at)
      && within(response.receivedAt, r.receivedAt, terminal.receivedAt) && within(terminal.receivedAt, response.receivedAt, deadline) ? { response, terminal } : null;
  };
  const exchange = finished(post, request.status, end);
  if (!exchange) return null;
  const byPhase = (phase) => events.filter((e) => e.event === "native-clock-sample" && e.phase === phase + "-native-clock");
  const initialClocks = byPhase("initial"), terminalClocks = byPhase("terminal"), bounds = journal.boundaries;
  const live = journal !== evidence.platformLifecycle && bounds?.endedAt === undefined;
  const [firstClock] = initialClocks, [lastClock] = terminalClocks;
  const sample = (clock) => clock && Number.isFinite(clock.at) && within(clock.startedAt, 0, clock.receivedAt);
  if (initialClocks.length !== 1 || !sample(firstClock) || !within(bounds?.startedAt, firstClock.receivedAt, start) || post.at < firstClock.at) return null;
  if (live ? terminalClocks.length !== 0 : terminalClocks.length !== 1 || !sample(lastClock)
    || !within(bounds.terminalStartedAt, end, lastClock.startedAt) || !within(lastClock.receivedAt, lastClock.startedAt, bounds.endedAt)
    || !within(post.at, firstClock.at, lastClock.at)) return null;
  const actionClocks = byPhase(`leptos-${action.id}`), [actionClock] = actionClocks;
  if (actionClocks.length !== 1 || !sample(actionClock)
    || !within(d.identityObservation.finishedAt, bounds.startedAt, actionClock.startedAt)
    || !within(actionClock.receivedAt, actionClock.startedAt, start)
    || !within(actionClock.navigationStart, firstClock.at, actionClock.at) || !within(actionClock.at, firstClock.at, post.at)
    || !Number.isFinite(submit.timeOrigin) || !Number.isFinite(submit.elapsedMs) || submit.elapsedMs < 0
    || submit.at !== submit.timeOrigin + submit.elapsedMs) return null;
  const clocks = live ? [firstClock, actionClock] : [firstClock, actionClock, lastClock];
  const low = Math.max(...clocks.map((s) => s.at * 1000 - s.receivedAt));
  const high = Math.min(...clocks.map((s) => s.at * 1000 - s.startedAt));
  const dispatchEpoch = origin + post.at * 1000;
  const navigationEpoch = origin + actionClock.navigationStart * 1000;
  const requestTime = exchange.response.timing.requestTime;
  // Convert Chromium's resource clock to the epoch used by Playwright, allowing
  // only for their timestamp rounding. This is not an action timing budget.
  if (low > high || !within(submit.timeOrigin, navigationEpoch - high - 2, navigationEpoch - low + 2)
     // Event.timeStamp is relative to the document's NavigationStart. Compare on
     // Chromium's own clock rather than ordering within an uncertain host offset.
     // Allow for the whole 100 us reduced-resolution tick at the event boundary.
     || !within(submit.elapsedMs, (actionClock.at - actionClock.navigationStart) * 1000, (post.at - actionClock.navigationStart) * 1000 - .1)
     || submit.at > origin + post.receivedAt
     || !within(post.wall, dispatchEpoch - high - 2, dispatchEpoch - low + 2)
    || !Number.isFinite(requestTime)
    || Math.abs(post.wall + (requestTime - post.at) * 1000 - request.leptos.at) > 2
    || post.wall > origin + post.receivedAt + 2
    || post.wall + (exchange.terminal.at - post.at) * 1000 > origin + exchange.terminal.receivedAt + 2) return null;
  const receivedScripts = [post.leptosInitiator.glue, post.leptosInitiator.wasm].map((id) =>
    events.filter((e) => e.event === "leptos-asset-script" && e.script === id && e.uniqueId === d.identityObservation.uniqueId
      && e.frame === d.frame));
  const [[glue], [wasm]] = receivedScripts;
  if (receivedScripts.some((rows) => rows.length !== 1) || !distinctLeptosScripts(glue, wasm)
    || glue.frame !== d.frame || glue.uniqueId !== d.identityObservation.uniqueId) return null;
  const contexts = events.filter((e) => e.event === "Runtime.executionContextCreated" && e.context === glue.context && e.uniqueId === glue.uniqueId);
  const [context] = contexts;
  if (contexts.length !== 1 || context.default !== true || context.frame !== d.frame || !within(context.receivedAt, 0, d.observedAt)
    || events.some((e) => within(e.receivedAt, context.receivedAt, post.receivedAt)
       && (e.event === "Runtime.executionContextsCleared" || e.event === "Runtime.executionContextDestroyed" && e.context === context.context
         || e.event === "Page.frameNavigated" && e.frame === d.frame && e.loader !== d.loader && e.receivedAt >= d.observedAt))) return null;
  const namespaces = events.filter((e) => e.event === "native-network-observer");
  const [ns] = namespaces;
  if (namespaces.length !== 1 || ns.namespaceKind !== "observer-assigned" || ns.targetId !== d.frame
    || typeof ns.observerSession !== "string" || !ns.observerSession.length) return null;
  // Settlement drains both body observers. The global request multiset cannot
  // tell which write received a body, and the payload digest is for the request.
  const postBodies = events.filter((e) => e.request === post.request && ["native-response-body", "native-document-body"].includes(e.event));
  const [postBody] = postBodies, decodedBytes = request.bytes?.decodedBody;
  if (postBodies.length !== 1 || postBody.event !== "native-response-body" || postBody.observerSession !== ns.observerSession
    || postBody.targetId !== ns.targetId || postBody.originId !== nativeOriginId(ns, post, 0) || postBody.hop !== 0
    || postBody.dispatchAt !== post.at || postBody.frame !== post.frame || postBody.loader !== post.loader
    || postBody.method !== post.method || postBody.urlSha256 !== post.urlSha256 || postBody.status !== request.status
    || !within(postBody.queuedAt, exchange.terminal.receivedAt, postBody.startedAt)
    || !within(postBody.startedAt, postBody.queuedAt, postBody.receivedAt) || !within(postBody.receivedAt, postBody.startedAt, end)
    || !hash(request.bodySha256) || postBody.bodySha256 !== request.bodySha256
    || !Number.isSafeInteger(decodedBytes) || decodedBytes < 0 || decodedBytes > 16 * 1024 ** 2 || postBody.bytes !== decodedBytes) return null;
  const read = row.readback, domRead = row.dom?.readWindow, readClock = read?.clock;
  // Use the shared host monotonic clock for ordering, not a whole-millisecond
  // pause between observations. Wall stamps still corroborate the saved read.
  if (read?.outcome !== "read" || ![domRead?.startedAt, domRead?.finishedAt, read.startedAt, read.finishedAt].every(Number.isSafeInteger)
     || !within(domRead.startedAt, Math.floor(origin + row.resourcesAtDOM.at), domRead.finishedAt)
     || !within(read.startedAt, domRead.finishedAt, read.finishedAt)
     || !within(row.domObservedAt, row.resourcesAtDOM.at, readClock?.startedAt)
     || !within(readClock?.finishedAt, readClock?.startedAt, row.resources?.at)
     || domRead.finishedAt > origin + row.domObservedAt + 2
     || Math.abs(origin + readClock.startedAt - read.startedAt) > 2
     || Math.abs(origin + readClock.finishedAt - read.finishedAt) > 2) return null;
  for (const [asset, script] of [[leptosClient, glue], [leptosWasm, wasm]]) {
    const loads = events.filter((e) => e.event === post.event && e.frame === post.frame && e.loader === post.loader
      && e.method === "GET" && e.redirectStatus === null && e.urlSha256 === urlHash(asset) && e.receivedAt < start);
    const [load] = loads;
    if (loads.length !== 1 || script.urlSha256 !== load.urlSha256) return null;
    const served = finished(load, 200, start), code = script.code;
    // Streaming compilation may parse before loadingFinished, but not before headers.
    if (!served || !within(script.receivedAt, served.response.receivedAt, start)
      || !within(script.receivedAt, context.receivedAt, start)
      || !within(code?.startedAt, script.receivedAt, code?.finishedAt) || !within(code.finishedAt, code.startedAt, start)
      || !hash(code.sha256) || !Number.isSafeInteger(code.bytes) || code.bytes < 1 || code.bytes > 16 * 1024 ** 2) return null;
    const bodies = events.filter((e) => e.event === "native-response-body" && e.request === load.request);
    const [body] = bodies;
    if (bodies.length !== 1 || body.observerSession !== ns.observerSession || body.targetId !== ns.targetId
      || body.originId !== nativeOriginId(ns, load, 0) || body.hop !== 0 || body.dispatchAt !== load.at
      || body.frame !== load.frame || body.loader !== load.loader || body.method !== "GET" || body.status !== 200
      || body.urlSha256 !== load.urlSha256 || !within(body.receivedAt, served.terminal.receivedAt, start)
      || body.bodySha256 !== code.sha256 || body.bytes !== code.bytes) return null;
  }
  return path;
}

export function writeDestination(request, { app, architecture, js, form }) {
  if (app === "react-router" && architecture === "react-router" && js && request.method === "POST" && request.transport === "router"
    && [200, 400, 422].includes(request.status) && !request.failure && request.completed && routerProof(request, form, "action")
    && request.path === form.router.wirePath && form.enhancement?.path === form.action && form.enhancement.transport === "router") return form.action;
  return request.path;
}

export function normalizeReactRouterCase(record) {
  if (record.architecture !== "react-router" || !record.environment?.js) return record;
  for (const step of record.steps ?? []) for (const request of step.requests) if (request.nativeProtocol?.framework === "react-router") {
    if (request.failure || request.completed !== true) throw new Error("Failed/unfinished native Single Fetch requests cannot be normalized into success");
    const env = { app: "react-router", architecture: record.architecture, js: true, form: request.nativeProtocol.form };
    request.path = request.method === "POST" ? writeDestination(request, env) : navigationDestination(request, env);
    for (const key of ["nativeData", "nativeProtocol", "resource", "type", "completed", "failure"]) delete request[key];
  }
  return record;
}

// Applied to an already captured strict case by validateBrowserCapture's public
// normalization hook. Native payload evidence is mandatory, not an app-name waiver.
export function normalizeSvelteKitCase(record) {
  if (record.architecture !== "sveltekit" || !record.environment?.js) return record;
  for (const step of record.steps ?? []) for (const request of step.requests) {
    if (request.nativeData) {
      const { nativeData, resource, type, ...wire } = request;
      request.path = navigationDestination(request, { app: "sveltekit", architecture: record.architecture, js: true });
      delete request.nativeData; delete request.resource; delete request.type;
      // The hook receives a clone. The raw capture's physical path is immutable.
      if (Object.keys(wire).length !== Object.keys(request).length) throw new Error("unexpected native request normalization fields");
    }
  }
  return record;
}
