import { nativeOriginId } from "./cancellations.mjs";

// Call sites from the pinned Marketplace build, not a framework-wide allowance.
// The CDP source hash must also match the exact response body in this loader.
const router = "748a0f4c42b5912e327aa017433eaac254441d9ea3f55b45bd57a679017f2e75";
const forms = "690e73bd70d1a76210d14f98926d6158b629258ae2cbe8b2ca24508b223c93e1";
const paths = {
  [router]: "/_app/immutable/chunks/DWHVEs9q.js",
  [forms]: "/_app/immutable/chunks/o2VmYVzR.js",
};
const sites = new Map([
  ...[18829, 19059, 19153, 20992, 21911, 22179].map((column) => [`listeners:window:2:${column}:${router}`, "router"]),
  ...[16116, 16477, 16511, 19234, 20439].map((column) => [`listeners:document-element:2:${column}:${router}`, "router"]),
  [`listeners:document:0:3724:${forms}`, "forms"],
  [`timers:one-shot-clock:1:19569:${router}`, "version-check"],
  [`timers:one-shot-clock:2:20296:${router}`, "navigation"],
]);
const positive = (n) => Number.isSafeInteger(n) && n > 0;
const ordered = (...times) => times.every((t, i) => Number.isFinite(t) && t >= 0 && (!i || t >= times[i - 1]));
const text = (v) => typeof v === "string" && v.length > 0;
const digest = (v) => typeof v === "string" && /^[a-f0-9]{64}$/.test(v);
const one = (rows) => rows.length === 1 ? rows[0] : null;

function bodyMatches(events, ns, realm, commit, path, urlSha256, bodySha256, at) {
  const d = one(events.filter((r) => r.event === "Network.requestWillBeSent"
    && r.frame === realm.frame && r.loader === realm.loader && r.path === path));
  if (!d || d.type !== "Script" || d.method !== "GET" || d.redirectStatus !== null || d.sameDocumentOrigin !== true
    || d.urlSha256 !== urlSha256 || !text(d.request)) return false;
  const rows = events.filter((r) => r.request === d.request);
  const find = (event) => one(rows.filter((r) => r.event === event));
  const r = find("Network.responseReceived"), f = find("Network.loadingFinished"), body = find("native-response-body");
  return d === find(d.event) && r?.status === 200 && r.type === "Script" && r.frame === realm.frame && r.loader === realm.loader
    && f && !rows.some((r) => r.event === "Network.loadingFailed") && body?.observerSession === ns.observerSession
    && body.targetId === ns.targetId && body.originId === nativeOriginId(ns, d, 0) && body.hop === 0
    && body.dispatchAt === d.at && body.frame === realm.frame && body.loader === realm.loader
    && body.method === "GET" && body.status === 200 && body.urlSha256 === urlSha256 && body.bodySha256 === bodySha256
    && positive(body.bytes) && body.bytes <= 1024 ** 2 && body.receivedAt - body.queuedAt <= 1000
    && ordered(commit.receivedAt, d.receivedAt, r.receivedAt, f.receivedAt, body.queuedAt, body.startedAt, body.receivedAt, at);
}

// This proves one resource snapshot only. It cannot settle navigation,
// retirement, the request ledger, or the cell verdict.
export function replaySvelteKitDocumentSample(j, sample, receipt, { start, end, settled }) {
  const b = j?.boundaries, events = j?.events, counts = sample?.unattributed, active = sample?.unattributedDetails;
  if (j?.schema !== "native-browser-platform-lifetimes/v2" || j.contextConfiguration?.javaScriptEnabled !== true
    || j.coverage?.runtime !== true || j.coverage.pageFrames !== true || j.coverage.pageNetwork !== true
    || !Array.isArray(events) || events.length > 100000
    || !Array.isArray(j.realms) || typeof settled !== "boolean" || !sample || !receipt || !text(sample.observer) || !text(sample.scope)
    || !text(sample.realm) || sample.scriptExecutionEnabled !== true || sample.unsupported?.length !== 0
    || !ordered(b?.applicationStartedAt, start, sample.at, receipt.observedAt, end, b?.endedAt)
    || sample.observer !== receipt.observer || sample.scope !== receipt.scope || sample.realm !== receipt.realm
    || !Array.isArray(active) || !Array.isArray(receipt.registrations) || active.length !== receipt.registrations.length
    || active.length < 12 || active.length > 14 || counts?.subscriptions !== 0 || counts?.connections !== 0 || counts?.pendingTasks !== 0
    || Object.keys(counts).length !== 5
    || counts.listeners !== active.filter((row) => row?.kind === "listeners").length
    || counts.timers !== active.length - counts.listeners) return false;
  const realm = one(j.realms.filter((r) => r.realm === sample.realm));
  const ns = one(events.filter((r) => r.event === "native-network-observer"));
  if (!realm || !ns || realm.frame !== j.target?.target || ns.targetId !== realm.frame || ns.namespaceKind !== "observer-assigned"
    || !text(ns.observerSession) || !ordered(ns.receivedAt, b.startedAt) || !text(realm.loader) || !text(realm.uniqueId) || !positive(realm.context)
    || ["context", "uniqueId", "frame", "loader"].some((key) => receipt[key] !== realm[key])) return false;
  const commit = one(events.filter((r) => r.event === "Page.frameNavigated" && r.frame === realm.frame && r.loader === realm.loader));
  const created = one(events.filter((r) => r.event === "Runtime.executionContextCreated" && r.default === true
    && r.context === realm.context && r.uniqueId === realm.uniqueId && r.frame === realm.frame));
  if (commit?.parent !== null || !created || !ordered(b.applicationStartedAt, commit.receivedAt, created.receivedAt, realm.observedAt, sample.at)
    || events.some((r) => r !== created && created.receivedAt <= r.receivedAt && r.receivedAt <= receipt.observedAt
      && (r.event === "Runtime.executionContextsCleared"
        || r.event === "Runtime.executionContextDestroyed" && (r.context === realm.context || r.uniqueId === realm.uniqueId)
        || r.event === "Runtime.executionContextCreated" && (r.context === realm.context || r.default && r.frame === realm.frame)
        || ["Page.frameNavigated", "Page.frameDetached"].includes(r.event) && r.frame === realm.frame))) return false;

  const seen = new Set(), ids = new Set(), targets = new Map(), bodies = new Map(), kinds = [];
  for (const [i, tuple] of receipt.registrations.entries()) {
    if (!Array.isArray(tuple) || tuple.length !== 8) return false;
    const [kind, id, target, type, line, column, url, body] = tuple;
    const detail = active[i], key = `${kind}:${type}:${line}:${column}:${body}`, site = sites.get(key);
    if (!site || seen.has(key) || ids.has(id) || !positive(id) || !positive(target) || !digest(url)
      || settled && site === "navigation" || !Number.isSafeInteger(line) || !Number.isSafeInteger(column)
      || detail?.kind !== kind || detail.documentTarget?.length !== 3
      || [id, target, type].some((v, k) => v !== detail.documentTarget[k])) return false;
    // The listeners on Window and the document element must really share
    // their respective target; the clocks each have their own identity.
    if (kind === "listeners") {
      if (targets.has(type) && targets.get(type) !== target) return false;
      targets.set(type, target);
    }
    if (!bodies.has(body)) {
      if (!bodyMatches(events, ns, realm, commit, paths[body], url, body, sample.at)) return false;
      bodies.set(body, url);
    } else if (bodies.get(body) !== url) return false;
    kinds.push(site); seen.add(key); ids.add(id);
  }
  return kinds.filter((kind) => kind === "router").length === 11 && kinds.includes("version-check")
    && new Set(targets.values()).size === targets.size;
}
