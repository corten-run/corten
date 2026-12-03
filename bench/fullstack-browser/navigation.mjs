import { createHash } from "node:crypto";

// Physical URLs remain in the ledger. Only observed native router requests get
// a logical destination; this never turns a document/fetch into a router request.
export function navigationDestination(request, { app, architecture, js, form }) {
  if (!js || request.method !== "GET" || request.transport !== "router" || request.status !== 200 || request.failure) return request.path;
  if (app === "nextjs" && architecture === "next-pages") {
    const match = /^\/_next\/data\/([^/]+)(\/marketplace\/[^/]+\/item_[1-9]\d*)\.json$/.exec(request.path);
    if (match && ![".", ".."].includes(match[1])) return match[2];
  }
  if (app === "sveltekit" && architecture === "sveltekit" && request.resource === "fetch"
    && /^application\/json\b/.test(request.type ?? "")) {
    const match = /^(\/marketplace\/(?:en-US|fr-FR|de-DE)\/item_[1-9]\d*)\/__data\.json$/.exec(request.path);
    if (match && request.nativeData?.framework === "sveltekit" && request.nativeData.type === "data"
      && Array.isArray(request.nativeData.nodes) && request.nativeData.nodes.includes("data")) return match[1];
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
  raw: "3996b6920e849bc296ff1239ed97a7cfbad8f4dd04323637e7454e3776c6185b",
  forward: "d7619ff16a9e4ee77462d1541f223a5311c7dda3ea3ac247c827a263136d074b",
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

export const leptosWriteMissing = "Leptos JavaScript write lacks a matching native form submit and server-action fetch";

const leptosItemPath = /^\/marketplace\/(en-US|fr-FR|de-DE)\/(item_[1-9]\d*)$/;
const leptosFields = ["tag", "item_id", "email", "target_price"];
const leptosFieldsHash = (values) => createHash("sha256").update(JSON.stringify(values)).digest("hex");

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
    || form.leptosAction !== "/api/marketplace-alert") return null;
  return form.leptosAction;
}

export function leptosFormEnhancement(form, pageURL) {
  const path = leptosFormPath(form), page = URL.parse(pageURL);
  if (!path || !page || page.protocol !== "http:" || page.hostname !== "127.0.0.1" || page.username || page.password
    || page.pathname !== form.action) return null;
  return { path, transport: "fetch", port: Number(page.port || "80"),
    documentSha256: createHash("sha256").update(page.href).digest("hex") };
}

export function leptosWriteEndpoint({ formBefore: form, leptosSubmit: submit }, request, action, initial) {
  const path = leptosFormPath(form), port = form?.enhancement?.port;
  const item = typeof action?.path === "string" && leptosItemPath.exec(action.path);
  if (!path || !item || form.action !== action.path || form.enhancement?.path !== path
    || !Number.isInteger(port) || port < 1 || port > 65535
    || form.enhancement.transport !== "fetch" || request?.method !== "POST"
    || request.path !== path || request.transport !== "fetch" || request.resource !== "fetch"
    || !request.query || typeof request.query !== "object" || Array.isArray(request.query) || Object.keys(request.query).length
    || request.completed !== true || request.failure !== null || request.captureError !== undefined) return null;
  const { documentSha256 } = form.enhancement;
  const input = action.input;
  if (typeof documentSha256 !== "string" || !/^[a-f0-9]{64}$/.test(documentSha256)
    || submit?.documentSha256 !== documentSha256 || submit.prevented !== true
    || request.leptos?.documentSha256 !== documentSha256
    || !Number.isFinite(submit.at) || submit.at <= 0 || !Number.isFinite(request.leptos.at) || request.leptos.at < submit.at
    || typeof input?.email !== "string" || typeof input?.target_price !== "string"
    || request.leptos.payloadSha256 !== leptosFieldsHash([item[1], item[2], input.email, input.target_price])) return null;
  // The form's port is only a candidate until the earlier, independent document GET confirms it.
  const firstPath = initial?.action?.path;
  if (initial?.action?.kind !== "initial" || typeof firstPath !== "string" || !Array.isArray(initial.requests)
    || !leptosItemPath.test(firstPath)) return null;
  const base = `http://127.0.0.1:${port}`;
  const urlHash = (pathname) => createHash("sha256").update(new URL(pathname, base).href).digest("hex");
  const documents = initial.requests.filter((r) => r && r.method === "GET" && r.resource === "document" && r.path === firstPath);
  const [document] = documents;
  if (documents.length !== 1 || document.status !== 200 || document.completed !== true || document.failure !== null
    || document.captureError !== undefined || document.urlSha256 !== urlHash(firstPath)) return null;
  return request.urlSha256 === urlHash(path) ? path : null;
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
