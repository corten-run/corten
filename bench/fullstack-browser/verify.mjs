// Offline, read-only replay of saved native diagnostics. Never a qualification waiver.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { constants, closeSync, existsSync, fstatSync, lstatSync, openSync, readFileSync, readSync, readdirSync, realpathSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { alertsFromReadback, candidates, nativeFailures, parseOptions, retainedFamilies, schema, settings, sha256, validateTargets } from "./contract.mjs";
import { exportBrowserCaptures, lacksLivewireRetirement, lacksLivewireWrite, missingLivewireRetirement, missingLivewireWrite } from "./capture.mjs";
import { recordSchema, cellReader, cellRecordName } from "./cell-records.mjs";
import { readbackEntries, reconcileNativeNetwork, reconcileRequests, semanticRequestKey } from "./ledger.mjs";
import { lateHomeFailure, replayCanceledHomeClose, replayLateHomeTail } from "./late-home.mjs";
import { accountsForActionResources, cleanupObserved, oldHomeCancellation, replayDocumentNavigation, replayJSReplacement,
  replayHotwireDocumentResources, replayLeptosDocumentResources, replayLivewireDocumentResources,
  replaySvelteKitDocumentResources, usesReplacementDocumentResources } from "./document-navigation.mjs";
import { reconcileUpstream } from "./upstream.mjs";
import { classifyNoJSRequests, replacedRealm, validatePlatformRetirement } from "./lifecycle.mjs";
import { expectedMutationBaseline, fallbackProbeKinds, leptosActionProbesProved, leptosWriteEndpoint, leptosWriteMissing, navigationDestination, nuxtSubmitMissing, writeDestination } from "./navigation.mjs";
import { records as fixtureRecords } from "../marketplace/fixtures.mjs";
import { comparePage } from "../marketplace/check.mjs";
import { labels } from "../marketplace/records.mjs";
import { createBrowserPlan } from "../workloads/browser.mjs";
import { validateBindingArtifact } from "./binding-artifact.mjs";
import { nuxtActionWriteEndpoint, replayActionBinding, validateBindingWindow, validateBindingClockPhase } from "./binding-window.mjs";
import { openEvidence, encoded } from "./native-evidence.mjs";
import { replaySource, replayBuildContext, replayTools } from "./native-source.mjs";
import { replayExecution } from "./native-execution.mjs";
import { replayWorkerAbsence, replayPeerApplicability, expectedNativeExitCode } from "./native-lifetimes.mjs";
import { replayResponse } from "./native-responses.mjs";
import { definition } from "../workloads/registry.mjs";

const here = dirname(fileURLToPath(import.meta.url)), repo = resolve(here, "../..");
const hash = /^[a-f0-9]{64}$/, commitId = /^[a-f0-9]{40}$/;
const object = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
const text = (v) => typeof v === "string" && v.length > 0;
const finite = (v) => Number.isFinite(v) && v >= 0;
const integer = (v) => Number.isSafeInteger(v) && v >= 0;
const list = (v) => Array.isArray(v) && v.every((s) => typeof s === "string");
const keys = ["subscriptions", "connections", "listeners", "timers", "pendingTasks"];
const same = (a, b, message) => need(isDeepStrictEqual(a, b), message);
const need = (ok, message) => assert.ok(ok, message);
const exactKeys = (v, names, message) => same(object(v) ? Object.keys(v).sort() : null, [...names].sort(), message);
const cleanSnapshot = sha256(JSON.stringify({ diff: "", untracked: [] }));
const nativeCaseSources = new Map(definition("fullstack-browser").cases.map((p) => [p.key, p.source]));
const nativeCaseJS = new Map(definition("fullstack-browser").cases.map((p) => [p.key, p.js]));

function localPath(value) {
  need(text(value) && !/[\x00-\x1f\x7f]/.test(value) && !/^[\\/]{2}/.test(value), "Local filesystem path required; no network/device paths");
  need(!value.split(/[\\/]/).some((p) => p === ".." || /[. ]$/.test(p) && p !== "."), "Path traversal/ambiguous path component");
  need(!value.replace(/^[A-Za-z]:[\\/]/, "").includes(":"), "No URI, drive-relative path or alternate data stream");
  need(!value.split(/[\\/]/).some((p) => /^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\.|$)/i.test(p)), "No device path components");
  return value;
}

function savedFiles(folder, native = false) {
  localPath(folder);
  const root = resolve(repo, folder), entries = new Map();
  const identity = (s) => [s.dev, s.ino, s.size, s.mtimeMs, s.ctimeMs, s.nlink];
  const inspect = (path) => {
    const stat = lstatSync(path);
    need(!stat.isSymbolicLink(), "Symlink/junction evidence paths are forbidden");
    const canonical = (p) => process.platform === "win32" ? p.toLowerCase() : p;
    need(canonical(realpathSync(path)) === canonical(resolve(path)), "Reparse/aliased evidence paths are forbidden");
    need(stat.isDirectory() || stat.isFile() && stat.nlink === 1, "Evidence must be regular, singly linked files or directories");
    return stat;
  };
  const ancestors = [];
  for (let p = root;; p = dirname(p)) { ancestors.push(p); if (dirname(p) === p) break; }
  ancestors.reverse();
  const checkReparse = () => {
    if (process.platform !== "win32") return;
    // Check each entry's enumerated attributes, then recheck directories before
    // descending. No saved value is interpolated as code.
    const reparseExit = 42;
    try { execFileSync("powershell.exe", ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
      "$ErrorActionPreference='Stop'; $inputPaths=ConvertFrom-Json ([Console]::In.ReadToEnd()); " +
      "$drive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($inputPaths.root)); if($drive.DriveType -in @([IO.DriveType]::Network,[IO.DriveType]::Unknown,[IO.DriveType]::NoRootDirectory)){throw 'Local evidence drive required'}; " +
      `function RefuseReparse($a){if(($a -band [IO.FileAttributes]::ReparsePoint) -ne 0){exit ${reparseExit}}}; ` +
      "foreach($p in $inputPaths.ancestors){RefuseReparse ([IO.File]::GetAttributes($p))}; $script:nodes=1; " +
      "function Walk($p,$depth){$a=[IO.File]::GetAttributes($p); RefuseReparse $a; " +
      "if(($a -band [IO.FileAttributes]::Directory) -eq 0){throw 'Evidence directory changed'}; " +
      "foreach($child in ([IO.DirectoryInfo]::new($p)).EnumerateFileSystemInfos()){$script:nodes++; " +
      "if($depth -ge 3 -or $script:nodes -gt $inputPaths.maxNodes){throw 'Evidence inventory exceeds bounds'}; " +
      "$a=$child.Attributes; RefuseReparse $a; if(($a -band [IO.FileAttributes]::Directory) -ne 0){Walk $child.FullName ($depth+1)}}}; Walk $inputPaths.root 0"],
    { input: JSON.stringify({ root, ancestors, maxNodes: native ? 50100 : 100 }), windowsHide: true, stdio: ["pipe", "pipe", "pipe"], timeout: 15000 }); }
    catch (error) {
      if (error.status === reparseExit) throw new Error("Reparse evidence path forbidden");
      throw error;
    }
  };
  checkReparse();
  ancestors.forEach(inspect);
  let bytes = 0;
  const walk = (path, depth = 0) => {
    need(depth <= 3 && entries.size < (native ? 50100 : 100), "Evidence tree exceeds bounded inventory");
    const stat = inspect(path), name = relative(root, path).split(sep).join("/");
    entries.set(name, { path, stat: identity(stat), directory: stat.isDirectory() });
    if (stat.isDirectory()) for (const child of readdirSync(path).sort()) { localPath(child); walk(join(path, child), depth + 1); }
    else { bytes += stat.size; need(stat.size <= 256 * 1024 * 1024 && bytes <= 1024 ** 3, "Evidence size exceeds read-only validator bounds"); }
  };
  walk(root);
  const unchanged = () => {
    for (const p of ancestors) inspect(p);
    for (const entry of entries.values()) same(identity(inspect(entry.path)), entry.stat, "Evidence changed while validating");
    checkReparse();
  };
  return { root, entries, unchanged, hash(name) {
    const entry = entries.get(name); need(entry && !entry.directory, "Missing regular evidence hash member");
    const fd = openSync(entry.path, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
    try {
      same(identity(fstatSync(fd)), entry.stat, "Evidence changed before hashing");
      const digest = createHash("sha256"), buffer = Buffer.alloc(64 * 1024); let at = 0;
      while (at < entry.stat[2]) { const count = readSync(fd, buffer, 0, Math.min(buffer.length, entry.stat[2] - at), at); need(count > 0, "Truncated evidence hash member"); digest.update(buffer.subarray(0, count)); at += count; }
      same(identity(fstatSync(fd)), entry.stat, "Evidence changed during hashing");
      same(identity(lstatSync(entry.path)), entry.stat, "Evidence path changed during hashing"); return digest.digest("hex");
    } finally { closeSync(fd); }
  }, json(name, pretty = true) {
    const entry = entries.get(name); need(entry && !entry.directory, `Missing regular evidence file ${name}`);
    need(entry.stat[2] <= 32 * 1024 ** 2, "Saved JSON exceeds bounded parser budget");
    const fd = openSync(entry.path, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
    try {
      same(identity(fstatSync(fd)), entry.stat, "Evidence file identity changed before read");
      const bytes = readFileSync(fd), value = JSON.parse(bytes.toString("utf8"));
      // Exact producer encoding also rejects duplicate JSON keys and ambiguous encodings.
      need(bytes.equals(Buffer.from(JSON.stringify(value, null, pretty ? 2 : undefined) + (pretty ? "\n" : ""))), `Noncanonical/malformed saved JSON ${name}`);
      same(identity(fstatSync(fd)), entry.stat, "Evidence changed during read"); return value;
    } finally { closeSync(fd); }
  } };
}

function counts(v) {
  exactKeys(v, keys, "Complete resource count fields required"); need(keys.every((k) => integer(v[k])), "Malformed resource counts");
}
function resource(v) {
  need(object(v) && text(v.observer) && text(v.realm) && finite(v.at) && Array.isArray(v.scopes) && Array.isArray(v.unsupported), "Malformed native resource observation");
  counts(v.unattributed);
  const scopes = new Set();
  for (const row of v.scopes) { need(text(row.scope) && !scopes.has(row.scope) && typeof row.connected === "boolean", "Malformed/duplicate native resource scope"); scopes.add(row.scope); counts(row.owned); }
}
function retired(before, after) {
  if (!before?.scope || before.scope === after.scope) return null;
  if (before.realm !== after.realm) return replacedRealm(before, after);
  const found = after.scopes.find((s) => s.scope === before.scope);
  return { scope: before.scope, owned: found?.owned ?? null, connected: found?.connected ?? null, basis: "Document-start native primitive ledger", probeAvailable: Boolean(found) };
}
function architecture(app, native) {
  if (app === "nextjs") return native.nextPage?.startsWith("/marketplace/") ? "next-pages" : "unverified-next-architecture";
  if (app === "laravel") return native.components?.length && native.form?.binding?.startsWith("wire:submit") ? "livewire" : "blade";
  if (app === "rails") return native.turbo && !native.turboDisabled ? "hotwire" : "rails-controller";
  return native.markers?.[{ "react-router": "reactRouter", "tanstack-start": "tanstack" }[app] ?? app] ? app : `unverified-${app}-architecture`;
}
function requests(rows) {
  need(Array.isArray(rows), "Raw request ledger must be an array"); const ids = new Set();
  for (const r of rows) {
    need(object(r) && text(r.id) && !ids.has(r.id), "Missing/duplicate raw request ID"); ids.add(r.id);
    need(text(r.method) && /^[A-Z]+$/.test(r.method) && typeof r.path === "string" && /^\/(?!\/)/.test(r.path)
      && !/[\\?#\s\x00-\x1f]/.test(r.path) && object(r.query) && text(r.resource) && text(r.transport), "Malformed raw native request fields");
    need(Object.entries(r.query).every(([k, v]) => ["seller", "sort", "offers"].includes(k) && typeof v === "string"), "Non-public query fields in native request ledger");
    need(typeof r.completed === "boolean" && (r.status === null || Number.isInteger(r.status) && r.status >= 100 && r.status <= 599)
      && (r.failure === null || text(r.failure)) && (r.captureError === undefined || text(r.captureError)) && typeof r.hasCsp === "boolean", "Malformed native request outcome");
    need(r.input === null || object(r.input) && Object.keys(r.input).sort().join() === "email,target_price"
      && Object.values(r.input).every((v) => v === null || typeof v === "string"), "Malformed public POST input");
    need(list(r.components) && (r.bodySha256 === null || hash.test(r.bodySha256)), "Malformed native request component/body hash");
    if (r.livewireSaveComponent !== undefined) need(r.method === "POST" && r.transport === "livewire"
      && (r.livewireSaveComponent === null || text(r.livewireSaveComponent) && r.components.includes(r.livewireSaveComponent)),
    "Malformed Livewire save component");
    if (r.livewireRequest !== undefined) need(r.method === "POST" && r.transport === "livewire" && object(r.livewireRequest)
      && Object.keys(r.livewireRequest).sort().join() === "at,documentSha256" && hash.test(r.livewireRequest.documentSha256)
      && (r.livewireRequest.at === null || finite(r.livewireRequest.at)), "Malformed Livewire request clock");
    need(r.bytes === null || object(r.bytes) && ["encodedBody", "headers", "decodedBody"].every((k) => r.bytes[k] === null || integer(r.bytes[k])), "Malformed measured request bytes");
    if (r.completed && !r.failure && !r.captureError && !(r.status >= 300 && r.status < 400)) need(r.bytes && integer(r.bytes.decodedBody) && hash.test(r.bodySha256), "Successful native request lacks measured body/hash receipts");
  }
}

function ssrResponse(row, block) {
  const doc = row.document;
  if (doc === null || doc === undefined) { block("Independent SSR response observation unavailable"); return; }
  need(object(doc), "Malformed independent SSR response observation");
  const present = (value) => value !== null && value !== undefined;
  for (const key of ["observer", "scope"]) {
    if (present(doc[key])) need(text(doc[key]), "Malformed independent SSR parser identity");
    else block("Independent SSR parser identity unavailable");
  }
  if (present(doc.responseSha256)) need(typeof doc.responseSha256 === "string" && hash.test(doc.responseSha256), "Malformed SSR response hash");
  else block("SSR response hash unavailable");
  if (present(doc.status)) need(Number.isInteger(doc.status) && doc.status >= 100 && doc.status <= 599, "Malformed SSR response status");
  else block("SSR response status unavailable");
  let path = null, query = null;
  if (present(doc.url)) {
    need(object(doc.url) && Object.keys(doc.url).every((k) => ["path", "query"].includes(k)), "Malformed SSR response URL");
    if (present(doc.url.path)) {
      need(typeof doc.url.path === "string" && /^\/(?!\/)/.test(doc.url.path) && !/[\\?#\s\x00-\x1f\x7f]/.test(doc.url.path), "Malformed SSR response path");
      path = doc.url.path;
    } else block("SSR response path unavailable");
    if (present(doc.url.query)) {
      need(object(doc.url.query) && Object.entries(doc.url.query).every(([k, v]) => ["seller", "sort", "offers"].includes(k) && typeof v === "string"), "Malformed SSR response query");
      query = doc.url.query;
    } else block("SSR response query unavailable");
  } else block("SSR response URL unavailable");
  const documents = row.requests.filter((r) => r.method === "GET" && r.resource === "document" && !(r.status >= 300 && r.status < 400));
  if (!documents.length) { block("Native browser document response receipt unavailable for SSR binding"); return; }
  const matches = documents.filter((r) => (path === null || r.path === path) && (query === null || isDeepStrictEqual(r.query, query)));
  need(matches.length > 0, "SSR response URL contradicts native browser document request");
  // A matching hash/status cannot select a dispatch when its identity is ambiguous.
  if (matches.length !== 1) { block("SSR response has ambiguous native browser document identity"); return; }
  const native = matches[0];
  if (present(doc.status) && present(native.status)) same(doc.status, native.status, "SSR status contradicts native browser document response");
  if (present(doc.responseSha256) && present(native.bodySha256)) same(doc.responseSha256, native.bodySha256, "SSR hash contradicts native browser document response");
  if (!native.completed || native.failure || native.captureError || !present(native.bodySha256)) block("SSR native browser response body/completion proof unavailable");
}

function storeReads(e, profile, summary, app, endpoints, block, nativeProof) {
  const m = e.mutationProbes, entries = [[e.storeBefore, e.failures, "initial"]];
  for (const row of e.steps.filter((r) => r.action?.input)) entries.push([row.readback, row.failures, "write"]);
  if (m) entries.push([m.before, m.failures, "mutation baseline"], [m.otherContext?.before, m.failures, "other session initial"],
    [m.otherContext?.after, m.failures, "other session final"], ...(m.attempts ?? []).map((r) => [r.readback, m.failures, "rejection"]));
  const writes = new Set([...e.steps.flatMap((r) => [r.action?.path, r.formBefore?.action, r.formBefore?.updatePath,
    r.formBefore?.enhancement?.path, ...(r.requests ?? []).filter((q) => q.method === "POST").map((q) => q.path)]),
    ...(m?.attempts ?? []).map((r) => r.path)].filter(Boolean));
  let endpoint = endpoints.get(app) ?? (summary.options.targets === null ? "/api/alerts" : null);
  const observers = new Set(e.steps.flatMap((r) => [r.dom?.observer, r.document?.observer]).filter(Boolean));
  for (const [r, failures, phase] of entries) {
    if (r === null || r === undefined) { block(`Independent ${phase} readback unavailable`); continue; }
    need(object(r) && ["read", "failed", "unsupported"].includes(r.outcome), "Malformed independent readback outcome");
    for (const [key, expected] of [["source", profile.source], ["round", summary.options.round], ["case", profile.key]])
      if (r[key] !== undefined && r[key] !== null) same(r[key], expected, "Independent readback case/round/source identity contradicts run");
    if (r.path === null || r.path === undefined) block("Independent readback endpoint unavailable");
    else {
      need(typeof r.path === "string" && /^\/(?!\/)[^?#\\\s\x00-\x1f\x7f]+$/.test(r.path)
        && !r.path.startsWith("/marketplace/") && !writes.has(r.path), "Independent readback is not a separate native store endpoint");
      endpoint ??= r.path; same(r.path, endpoint, "Independent readback endpoint changed within native target/round"); endpoints.set(app, endpoint);
    }
    if (r.status !== null && r.status !== undefined) need(Number.isInteger(r.status) && r.status >= 100 && r.status <= 599, "Malformed independent readback HTTP status");
    if (r.outcome !== "read") {
      need(text(r.reason), "Failed/unsupported independent readback lacks a reason");
      if (r.outcome === "failed") need(e.functionalChecksPassed !== true && failures?.length > 0, "Failed independent readback hidden by functional outcome");
      block("Independent native store read failed or unsupported"); continue;
    }
    if (r.status === null || r.status === undefined) block("Independent readback HTTP status unavailable");
    else same(r.status, 200, "Successful independent readback contradicts native HTTP status");
    if (r.via === null || r.via === undefined) block("Independent readback method unavailable");
    else same(r.via, "independent-read", "Readback reused a non-independent response");
    if (r.observer === null || r.observer === undefined) block("Independent readback observer unavailable");
    else { need(text(r.observer) && !observers.has(r.observer), "Independent readback observer missing/reused"); observers.add(r.observer); }
    if (r.alerts === null || r.alerts === undefined) block("Independent readback store contents unavailable");
    else { need(Array.isArray(r.alerts), "Malformed independent readback contents"); alertsFromReadback(r.alerts); }
  }
  if (!nativeProof?.readbacks) block("Independent readback endpoint/context/source binding is not independently bundled; custom target paths are never opened");
}

function observationTiming(e, block, profile, app, interruptedAt) {
  let latest = e.clock.startedAt, previous = e.clock.startedAt;
  const windows = [];
  const durationKeys = ["dispatchMs", "visibleChangeObservedMs", "settledObservedMs"];
  for (const row of e.steps) {
    need(finite(row.at), "Malformed native action start");
    // row.at precedes dispatch preparation; start + duration is only a lower bound.
    const start = e.clock.startedAt + row.at;
    need(finite(start) && start >= previous, "Native action starts before the previous observation finished");
    let end = start;
    if (row.timing === null || row.timing === undefined) block("Action timing receipts unavailable");
    else {
      need(object(row.timing) && Object.keys(row.timing).every((k) => durationKeys.includes(k)), "Malformed action timing shape");
      let last = 0;
      for (const key of durationKeys) {
        const value = row.timing[key];
        if (value === null || value === undefined) { block("Action timing receipts incomplete"); continue; }
        need(finite(value) && value >= last, "Malformed or backwards action duration");
        last = value; end = start + value;
        need(finite(end), "Action duration exceeds the observation clock");
      }
    }
    for (const sample of [row.resourcesAtDOM, row.resources]) if (sample !== null && sample !== undefined) {
      need(finite(sample.at) && sample.at >= end, "Resource observation predates action timing evidence");
      end = sample.at;
    }
    const probe = row.platformRetirementProbe;
    if (probe) {
      need(finite(probe.receivedAt) && finite(probe.finishedAt) && probe.receivedAt >= end && probe.finishedAt >= probe.receivedAt, "Retirement probe predates dependent action observations");
      end = probe.finishedAt;
    }
    if (row.platformRetirement) need(finite(row.platformRetirement.retiredAt) && row.platformRetirement.retiredAt >= start
      && row.platformRetirement.retiredAt <= end, "Retirement predates its action or follows its observations");
    windows.push({ start, end }); latest = Math.max(latest, end); previous = end;
  }
  const ready = e.readiness;
  if (ready === null || ready === undefined) block("Native readiness observation unavailable");
  else {
    need(object(ready) && Object.keys(ready).every((k) => ["definition", "actionableObservedMs"].includes(k)), "Malformed native readiness shape");
    if (ready.definition === null || ready.definition === undefined) block("Native readiness definition unavailable");
    else need(text(ready.definition), "Malformed native readiness definition");
    const value = ready.actionableObservedMs;
    if (value === null || value === undefined) block("Native readiness timing unavailable");
    else {
      need(finite(value) && e.steps.length > 0, "Malformed native readiness duration");
      const first = e.steps[0], settled = first.timing?.settledObservedMs;
      if (finite(settled)) need(value >= settled, "Readiness predates initial action settlement");
      const at = e.clock.startedAt + first.at + value;
      need(finite(at), "Readiness exceeds the observation clock");
      if (first.resources) need(at <= first.resources.at, "Readiness follows the initial action observation");
      if (e.steps.length > 1) need(at <= e.clock.startedAt + e.steps[1].at, "Readiness follows a later action");
      latest = Math.max(latest, at);
    }
  }
  return Math.max(latest, receiptChronology(e, windows, block, profile, app, interruptedAt));
}

function receiptChronology(e, windows, block, { key: caseKey, js }, app, interruptedAt) {
  const origin = e.clock.startedAt, missing = (v) => v === null || v === undefined;
  for (const row of e.steps.filter((r) => r.formBefore?.enhancement?.bindingProof)) {
    if (!validateBindingWindow(row.formBefore.enhancement, e, row, row.bindingWindow?.case))
      block("Binding observation does not match its native pre-dispatch chronology");
  }
  let latest = origin;
  const time = (v, label, required = true, application = true) => {
    if (missing(v)) { if (required) block(`Missing ${label} timestamp`); return null; }
    need(finite(v) && v >= origin, `Malformed/pre-case ${label} timestamp`);
    if (application) latest = Math.max(latest, v); return v;
  };
  const order = (a, b, label) => { if (!missing(a) && !missing(b)) need(a <= b, `${label} observations out of order`); };
  const sequence = (values, label) => { let prior = null; for (const value of values) { order(prior, value, label); if (!missing(value)) prior = value; } };
  const interval = (r, label, start = "startedAt", end = "finishedAt", application = true) => {
    if (!r) { block(`Missing ${label} receipt`); return [null, null]; }
    need(object(r), `Malformed ${label} receipt`);
    const bounds = [time(r[start], label, true, application), time(r[end], label, true, application)];
    sequence(bounds, label); return bounds;
  };
  const resources = [e.resourceBaseline, ...e.steps.flatMap((r) => [r.resourcesAtDOM, r.resources]),
    e.nativeCleanup?.before, e.nativeCleanup?.after, e.nativeCleanup?.released].filter(Boolean);
  for (const r of resources) {
    time(r.at, "resource");
    if (missing(r.scriptExecutionEnabled)) block("Resource JS configuration unavailable");
    else same(r.scriptExecutionEnabled, e.environment.js, "Resource JS configuration contradicts native profile");
  }
  const baseline = time(e.resourceBaseline?.at, "resource baseline");
  order(baseline, windows[0]?.start, "Resource baseline/action");
  if (!missing(e.cleanup?.closeMs)) need(finite(e.cleanup.closeMs), "Malformed harness context-close duration");
  const c = e.nativeCleanup;
  let cleanupEnd = windows.at(-1)?.end ?? baseline ?? origin;
  if (c) {
    const points = [c.before?.at, c.navigation?.at, c.after?.at, c.landingSettledAt, c.detachedAt, c.released?.at, c.probe?.at, c.probe?.afterAt];
    points.forEach((v) => time(v, "cleanup", false)); sequence([cleanupEnd, ...points], "Journey/cleanup");
    if (!c.before) block("Cleanup start receipt unavailable");
    if (c.probe) interval(c.probe, "retired DOM probe", "at", "afterAt");
    if (c.platformProbe) {
      const [start, end] = interval(c.platformProbe, "cleanup platform probe", "receivedAt");
      order(c.landingSettledAt ?? c.after?.at, start, "Cleanup/platform probe"); points.push(end);
    }
    cleanupEnd = Math.max(cleanupEnd, ...points.filter((v) => !missing(v)));
  }
  const j = e.platformLifecycle, b = j?.boundaries ?? {};
  if (c?.terminalResources) {
    const at = time(c.terminalResources.at, "terminal landing resource");
    if (e.architecture === "leptos" && e.environment.js === true && !c.landingResources && c.probe
      && text(c.before?.realm) && c.before.realm === c.after?.realm)
      sequence([b.terminalStartedAt, at, b.endedAt], "Leptos terminal resource/lifecycle seal");
    else order(b.endedAt, at, "Terminal lifecycle/landing resource");
  }
  if (j) {
    for (const key of ["startedAt", "applicationStartedAt", "terminalStartedAt", "endedAt"]) time(b[key], "lifecycle boundary");
    sequence([b.startedAt, baseline, b.applicationStartedAt, windows[0]?.start], "Pre-baseline/application lifecycle");
    sequence([b.applicationStartedAt, windows.at(-1)?.end, c?.before?.at, c?.after?.at, c?.probe?.afterAt, c?.platformProbe?.finishedAt,
      b.terminalStartedAt, b.endedAt], "Journey/terminal lifecycle");
    const journal = (saved, application) => {
      need(Array.isArray(saved.events), "Malformed lifecycle receipt array"); let prior = origin;
      for (const r of saved.events) {
        need(object(r), "Malformed lifecycle receipt");
        const received = time(r.receivedAt, "lifecycle receipt", true, application);
        order(prior, received, "Lifecycle receipt stream"); if (!missing(received)) prior = received;
        const started = time(r.startedAt, "lifecycle receipt start", false, application), finished = time(r.finishedAt, "lifecycle receipt finish", false, application);
        sequence([started, received, finished], "Lifecycle receipt");
        if (r.event === "Target.getTargets" || r.event === "native-clock-sample") {
          if (missing(started)) block("Lifecycle request start receipt unavailable");
          if (r.phase?.startsWith("initial")) order(received, b.startedAt, "Initial lifecycle inventory/clock");
          else if (r.phase?.startsWith("terminal")) order(b.terminalStartedAt, started, "Terminal lifecycle inventory/clock");
          else if (r.event === "native-clock-sample" && r.phase?.startsWith("binding-"))
            need(validateBindingClockPhase(r, e, caseKey, saved, interruptedAt), "Unbound or inconsistent native binding-clock phase");
          else if (r.event === "native-clock-sample" && r.phase?.startsWith("leptos-")) {
            const rows = e.steps.filter((row) => row.action?.input && r.phase === `leptos-${row.action.id}-native-clock`);
            need((application || saved.events.indexOf(r) < j.events.length) && app === "leptos" && js && rows.length === 1
              && saved.events.filter((clock) => clock.event === r.event && clock.phase === r.phase).length === 1,
              "Unbound native Leptos submit-clock phase");
            order(origin + rows[0].at, started, "Leptos submit-clock/action");
            order(received, rows[0].dispatchStartedAt, "Leptos submit-clock/action");
          } else need(false, "Unknown lifecycle inventory/clock phase");
        }
        if (r.event === "unique-context-read-probe" && missing(finished)) block("Lifecycle probe completion unavailable");
        if (r.event === "domain-enabled") order(received, b.startedAt, "Pre-baseline lifecycle domain");
        if (application) { order(received, b.endedAt, "Lifecycle receipt/terminal boundary"); order(finished, b.endedAt, "Lifecycle completion/terminal boundary"); }
      }
      for (const r of saved.observationFailures ?? []) {
        const at = time(r.at, "lifecycle observer failure", true, application);
        if (application) order(at, b.endedAt, "Observer failure/terminal boundary");
      }
    };
    journal(j, true);
    for (const phase of ["initial", "terminal"]) if (!j.events.some((r) => r.event === "Target.getTargets" && r.phase === phase)) block("Lifecycle target inventory incomplete");
    for (const r of j.realms ?? []) {
      const at = time(r.observedAt, "realm association"); order(at, b.endedAt, "Realm/terminal boundary");
      const created = j.events.find((v) => v.event === "Runtime.executionContextCreated" && v.uniqueId === r.uniqueId);
      if (created) order(created.receivedAt, at, "Context/realm dependency"); else block("Realm lacks native creation receipt");
      for (const sample of resources.filter((v) => v.realm === r.realm)) order(at, sample.at, "Realm/resource dependency");
    }
    for (const doc of j.documents ?? []) {
      const at = time(doc.observedAt, "parser document");
      sequence([b.applicationStartedAt, at, b.terminalStartedAt], "Application/parser/terminal lifecycle");
      const realm = j.realms?.find((r) => r.realm === doc.realm);
      if (realm) order(realm.observedAt, at, "Realm/parser dependency"); else block("Parser realm association unavailable");
      const index = e.steps.findIndex((r) => r.dom?.observer === doc.observer);
      if (index >= 0) sequence([e.steps[index].resources?.at, at, windows[index + 1]?.start ?? c?.before?.at ?? b.terminalStartedAt], "Action/parser dependency");
      else sequence([cleanupEnd, at, b.terminalStartedAt], "Post-cleanup parser dependency");
      const [start, end] = interval(doc.identityObservation, "parser URL identity");
      sequence([at, start, end, b.terminalStartedAt], "Dependent parser URL observation");
      if (doc.identityObservation?.uniqueId !== undefined && realm) same(doc.identityObservation.uniqueId, realm.uniqueId, "Parser identity contradicts native realm");
    }
    const h = e.harnessClosedLifecycle;
    if (h) {
      journal(h, false);
      same(h.events.slice(0, j.events.length), j.events, "Post-harness lifecycle changed the native receipt prefix");
      same(h.documents, j.documents, "Post-harness parser observations changed"); same(h.realms, j.realms, "Post-harness realm associations changed");
      same(h.boundaries, j.boundaries, "Post-harness lifecycle boundaries changed");
      same(h.target, j.target, "Post-harness native target identity changed");
      same(h.observationFailures?.slice(0, j.observationFailures?.length ?? 0), j.observationFailures, "Post-harness lifecycle failure prefix changed");
      for (const r of h.events.slice(j.events.length)) order(b.endedAt, r.receivedAt, "Post-native lifecycle receipt");
      for (const r of (h.observationFailures ?? []).slice(j.observationFailures?.length ?? 0)) order(b.endedAt, r.at, "Post-native observer failure");
    } else block("Post-harness lifecycle receipt journal unavailable");
  }
  const ledger = e.upstreamLedger;
  if (ledger) {
    const [start, end] = interval(ledger.baseline, "upstream baseline");
    order(end, baseline, "Upstream/resource baseline");
    order(end, j?.events?.[0]?.receivedAt, "Upstream/native observer initialization");
    let prior = end;
    for (const p of ledger.phases ?? []) {
      const [before, ready] = interval(p.before, "upstream phase before"), [after, done] = interval(p.after, "upstream phase after");
      sequence([prior, before, ready, after, done], "Upstream phases"); prior = done ?? ready ?? prior;
      const index = e.steps.findIndex((r) => r.action.id === p.phase);
      if (index >= 0) {
        sequence([windows[index].start, before, ready, e.steps[index].resourcesAtDOM?.at ?? e.steps[index].resources?.at], "Action/upstream begin");
        order(windows[index].end, after, "Action/upstream end"); order(done, windows[index + 1]?.start ?? c?.before?.at, "Upstream/next action or cleanup");
      }
      if (p.phase === "initial-store") sequence([b.applicationStartedAt, before, ready, after, done, windows[0]?.start], "Initial store phase");
      if (p.phase === "mutation-probes") { order(windows.at(-1)?.end, before, "Journey/mutation phase"); order(done, c?.before?.at, "Mutation/cleanup phase"); }
      if (p.phase === "cleanup") {
        order(ready, c?.before?.at, "Upstream/cleanup begin"); order(cleanupEnd, after, "Cleanup/upstream end"); order(done, b.terminalStartedAt, "Cleanup/terminal phase");
        for (const doc of j?.documents ?? []) if (!e.steps.some((r) => r.dom?.observer === doc.observer)) order(done, doc.observedAt, "Cleanup upstream/terminal parser");
      }
    }
    const [terminal, done] = interval(ledger.terminal, "upstream terminal");
    sequence([prior, b.endedAt, terminal, done], "Lifecycle/upstream terminal phase");
  }
  return latest;
}

const retainedResourcesFailure = "Retired native scope still owns browser resources";
const resourceFailure = (sample, allowedDetachedScope = null) => sample.unsupported.length > 0
  || Object.values(sample.unattributed).some(Boolean)
  || sample.scopes.some((row) => !row.connected && row.scope !== allowedDetachedScope && Object.values(row.owned).some(Boolean));

function retainedCleanupFailure(e, last, profile, records, domObservers) {
  const c = e.nativeCleanup;
  if (c?.outcome !== "failed" || !isDeepStrictEqual(c.failures, [retainedResourcesFailure])
    || !isDeepStrictEqual(e.failures, c.failures) || !e.functionalChecksPassed || !e.domChecksPassed
    || e.cleanup?.contextClosed !== true || !e.cleanup.nativePageScope
    || !c.before || !c.after || !c.released || !c.retired?.owned || !c.probe?.owned || !c.probe.afterResources
    || !c.dom || c.domError || !last?.resources || !last.dom?.native?.form
    || !Array.isArray(c.requests) || !Array.isArray(c.probe.requests) || c.probe.requests.length
    || !Array.isArray(c.probe.errors) || c.probe.errors.length || !Array.isArray(c.probe.dispatched)
    || c.platformProbe != null || c.landingResources != null || c.terminalResources != null) return false;
  const { before, after, released, probe, dom } = c, prior = last.resources;
  if (before.realm !== after.realm || before.realm !== released.realm) return false;
  const original = (sample) => sample.scopes.find((s) => s.scope === before.scope);
  need(text(before.scope) && before.realm === prior.realm && before.scope === prior.scope
    && original(before)?.connected === true && original(after)?.connected === false && original(released)?.connected === false
    && text(after.scope) && after.scope !== before.scope && after.scope === released.scope
    && [after, released].every((s) => s.scopes.some((row) => row.scope === s.scope && row.connected)),
  "Retained cleanup root identity differs from the same-realm resource observations");
  if (![before, after, released].every((r) => r.scriptExecutionEnabled === true && !resourceFailure(r, before.scope))) return false;
  need([prior, before, after, released, probe, dom].every((r) => text(r.observer))
    && new Set([prior, before, after, released, probe, dom].map((r) => r.observer)).size === 6
    && dom.scope === before.scope && probe.scope === before.scope && probe.kind === "retired-page-event"
    && c.navigation?.via === "native-header-link" && c.navigation.path === "/"
    && before.document?.path === last.action.path && before.document.locale === profile.locale
    && dom.path === before.document.path && dom.form?.action === dom.path && dom.form.method === "POST"
    && isDeepStrictEqual(dom.form.fields, last.dom.native.form.fields) && dom.form.enhancement === null,
  "Retained cleanup DOM/probe identity differs from the retired root");
  const otherObservers = [e.resourceBaseline, ...e.steps.flatMap((row) => [row.dom, row.document, row.resourcesAtDOM, row.resources]),
    ...readbackEntries(e).map(([read]) => read), ...(e.platformLifecycle?.documents ?? [])];
  for (const { observer } of [probe, dom])
    need(!domObservers?.has(observer) && !otherObservers.some((row) => row?.observer === observer), "Reused native cleanup observer");
  const times = [prior.at, before.at, c.navigation.at, after.at, c.detachedAt, released.at, probe.at, probe.afterAt];
  if (times.some((t) => t === undefined || t === null)) return false;
  need(times.every((t, i) => finite(t) && (!i || t >= times[i - 1])), "Retained cleanup observations out of order");
  if (probe.afterAt - probe.at < settings.observationMs || probe.afterAt - c.navigation.at > settings.maxCleanupMs
    || dom.error !== null || dom.enhancementUnavailable !== false || !dom.page) return false;
  comparePage(dom.page, records[last.action.itemId], profile.locale, { ...last.action.query, message: "" });
  const digests = [probe.beforeSha256, probe.immediateSha256, probe.afterSha256];
  if (!digests.every((sha) => typeof sha === "string" && hash.test(sha) && sha === digests[0])) return false;
  for (const value of [c.retired.owned, probe.owned, probe.afterResources]) counts(value);
  if (!Object.values(c.retired.owned).some(Boolean) || !isDeepStrictEqual(probe.owned, c.retired.owned)
    || !isDeepStrictEqual(probe.afterResources, c.retired.owned) || !probe.dispatched.every(text)
    || probe.dispatched.length !== probe.owned.listeners) return false;

  const network = reconcileNativeNetwork(e, false);
  if (network.outcome !== "reconciled") return false;
  const realms = e.platformLifecycle?.realms.filter((r) => r.realm === before.realm) ?? [];
  if (realms.length !== 1) return false;
  const [{ frame, loader, uniqueId }] = realms;
  const terminal = e.platformLifecycle.documents?.filter((r) => r.realm === before.realm && r.scope === after.scope
    && r.frame === frame && r.loader === loader && r.observedAt >= probe.afterAt
    && r.identityObservation?.uniqueId === uniqueId && hash.test(r.identityObservation?.documentSha256 ?? ""));
  if (terminal?.length !== 1 || !text(uniqueId)) return false;
  if (!text(frame) || !text(loader) || network.requests.some((r) => r.dispatch.receivedAt < c.navigation.at
    && (r.body?.receivedAt ?? r.terminal.receivedAt) > c.navigation.at)) return false;
  const settled = network.requests.filter((r) => r.dispatch.receivedAt >= c.navigation.at);
  const keysOf = (rows, select) => rows.map((r) => JSON.stringify(select(r))).sort();
  // Only same-origin reads that finish in the landing phase can belong to the cleanup link.
  return settled.every((r) => r.dispatch.method === "GET" && r.dispatch.sameDocumentOrigin === true
    && r.dispatch.frame === frame && r.dispatch.loader === loader && r.dispatch.type !== "Document"
    && r.dispatch.receivedAt < probe.at && (r.body?.receivedAt ?? r.terminal.receivedAt) <= released.at)
    && isDeepStrictEqual(keysOf(settled, (r) => r.phaseKey), keysOf(c.requests, semanticRequestKey));
}

export function replayCell(cell, profile, app, summary, records, block, endpoints, nativeProof = null) {
  need(object(cell) && ["not-run", "failed", "unsupported", "captured"].includes(cell.outcome) && typeof cell.qualificationPassed === "boolean", "Malformed native cell outcome");
  if (cell.evidence === null) {
    need(cell.outcome === "not-run" || cell.outcome === "failed", "Missing native evidence cannot support a positive/unsupported cell");
    need(cell.qualificationPassed === false && text(cell.reason), "Unavailable cell lacks honest outcome/reason");
    const prerequisite = nativeProof?.prerequisites.get(`${app}/${profile.key}`);
    if (prerequisite) return prerequisite;
    block("Native cell not executed or failed before observations"); return null;
  }
  const e = cell.evidence;
  need(object(e) && Array.isArray(e.steps) && e.steps.length <= profile.steps.length && list(e.failures) && list(e.gaps)
    && (e.functionalChecksPassed === undefined || typeof e.functionalChecksPassed === "boolean")
    && typeof e.domChecksPassed === "boolean", "Malformed native case evidence");
  if (e.functionalChecksPassed === undefined) block("Functional checks interrupted before aggregate observation");
  same(e.environment, { ...settings.profiles[profile.device], js: profile.js }, "Native environment differs from profile");
  need(e.clock?.origin === "node.performance.now" && finite(e.clock.startedAt), "Native observation clock missing/malformed");
  const last = e.steps.at(-1), journal = e.platformLifecycle, teardown = "Nuxt submit observer teardown unconfirmed";
  // Closing a possibly armed listener takes precedence over collecting a terminal clock.
  // The exact page target's destruction bounds receipts only for this interrupted failure.
  const destroyed = app === "nuxt" && profile.js && cell.outcome === "failed" && cell.qualificationPassed === false
    && e.functionalChecksPassed !== true && !e.domChecksPassed && e.failures.includes(teardown) && e.cleanup?.contextClosed === true
    && e.steps.length < profile.steps.length && last?.action?.input && last.failures?.includes(teardown) && last.dom === null && last.readback === null
    && !last.resourcesAtDOM && !e.mutationProbes && !e.nativeCleanup && journal?.boundaries?.terminalStartedAt === undefined
    && journal?.boundaries?.endedAt === undefined && text(journal?.target?.target) && Array.isArray(journal.events)
    ? journal.events.filter((r) => r?.event === "Target.targetDestroyed" && r.target === journal.target.target) : [];
  const interruptedAt = destroyed.length === 1 && finite(destroyed[0].receivedAt) && finite(last.dispatchStartedAt)
    && destroyed[0].receivedAt >= last.dispatchStartedAt ? destroyed[0].receivedAt : null;
  const latestObservation = observationTiming(e, block, profile, app, interruptedAt);
  storeReads(e, profile, summary, app, endpoints, block, nativeProof);
  if (e.resourceBaseline) { resource(e.resourceBaseline); same(e.resourceBaseline.scriptExecutionEnabled, profile.js, "Baseline JS configuration differs from profile"); }
  else block("Native resource baseline missing");
  if (e.storeBefore?.outcome === "read") {
    if (e.storeBefore.alerts?.length) need(!e.functionalChecksPassed && e.failures.length > 0, "Initial nonempty store hidden by functional summary");
  } else block("Initial empty independent store proof unavailable");
  let previous = null, domPass = true, allFunctional = e.steps.length === profile.steps.length;
  const semanticFailures = [];
  for (const [index, row] of e.steps.entries()) {
    same(row.action, profile.steps[index], "Raw native action differs from current plan/order");
    need(finite(row.at) && (!index || row.at >= e.steps[index - 1].at) && list(row.failures) && list(row.lifecycleFailures) && list(row.errors), "Malformed native step timing/errors");
    requests(row.requests);
    if (index === 0 || row.document !== null && row.document !== undefined) ssrResponse(row, block);
    if (row.resourcesAtDOM && row.dom) {
      resource(row.resourcesAtDOM); same(row.resourcesAtDOM.scope, row.dom.scope, "DOM/resource native scope identity differs");
    } else block("Native resources-at-DOM binding unavailable");
    const step = row.action;
    let passed = true;
    try {
      need(row.dom?.observer && row.dom.scope && row.dom.url?.path === step.path, "Missing/wrong independently observed DOM route");
      if (step.kind === "missing") need(row.dom.page === null && text(row.dom.error), "Missing native visible error");
      else {
        let message = step.kind === "invalid-email" ? labels[profile.locale].invalid_email : step.kind === "invalid-price" ? labels[profile.locale].invalid_price : "";
        if (step.kind === "accepted-write") {
          const values = { email: step.input.email, title: records[step.itemId].title, price: new Intl.NumberFormat(profile.locale, { style: "currency", currency: "USD" }).format(1.25) };
          message = labels[profile.locale].alert_set.replace(/\{(email|title|price)\}/g, (_, key) => values[key]);
        }
        const options = { ...step.query, message };
        comparePage(row.dom.page, records[step.itemId], profile.locale, options);
        if (row.document) comparePage(row.document.page, records[step.itemId], profile.locale, options);
      }
      if (index === 0) {
        if (row.document) need(row.document.observer !== row.dom.observer && row.document.scope !== row.dom.scope, "Independent initial SSR observation reused");
        const initial = architecture(app, row.dom.native);
        if (initial.startsWith("unverified-") && !row.document?.native) block("Independent SSR architecture markers unavailable");
        else same(e.architecture, initial.startsWith("unverified-") ? architecture(app, row.document.native) : initial, "Native architecture differs from observed markers");
      }
    } catch (error) { passed = false; semanticFailures.push(error.message); }
    // A retained failure may precede semantic extraction; it cannot claim a pass.
    if (row.domPassed) need(passed, `Stored DOM pass contradicts raw observation: ${semanticFailures.at(-1)}`);
    else { need(row.failures.length > 0 || !passed, "Stored DOM failure has no retained cause"); passed = false; }
    domPass &&= passed;
    const posts = row.requests.filter((r) => r.method === "POST");
    try {
      if (step.input) {
        need(posts.length === 1 && isDeepStrictEqual(posts[0].input, step.input), "Native write/input coverage missing");
        const enhancement = profile.js ? row.formBefore?.enhancement : null;
        if (app === "nextjs" && profile.js) {
          const artifact = summary.bindingArtifacts?.[app];
          if (artifact) same(e.bindingArtifact, { sha256: artifact.sha256, imageId: artifact.imageId, sourceCommit: artifact.sourceCommit }, "Native case/code artifact identity differs");
          if (!artifact || !replayActionBinding(enhancement, artifact, e, row, profile.key)) {
            block("Next emitted-code/native-binding effect proof unavailable or inconsistent");
            need(!e.functionalChecksPassed && row.failures.length, "Stored Next native pass lacks replayable binding effects");
          }
        }
        if (app === "nuxt" && profile.js) need(nuxtActionWriteEndpoint(row, posts[0], e, profile.key), nuxtSubmitMissing);
        else if (app === "leptos" && profile.js) need(leptosWriteEndpoint(row, posts[0], step, e), leptosWriteMissing);
        else {
          const endpoint = profile.js && posts[0].transport === "livewire" ? row.formBefore?.updatePath : enhancement?.path ?? row.formBefore?.action;
          need(endpoint && writeDestination(posts[0], { app, architecture: e.architecture, js: profile.js, form: row.formBefore }) === endpoint, "Native write lacks independent form binding");
        }
        if (enhancement) same(posts[0].transport, enhancement.transport, "Native enhancement transport mismatch");
        need(!lacksLivewireWrite(e.steps[index - 1]?.dom, row, posts[0], { app, js: profile.js, architecture: e.architecture }, e.clock),
          missingLivewireWrite);
        need((step.kind === "accepted-write" ? [200, 201, 202, 204, 302, 303] : [200, 302, 303, 400, 422]).includes(posts[0].status), "Unexpected native POST status");
        const accepted = profile.steps.find((s) => s.kind === "accepted-write");
        if (row.readback?.outcome === "read" && Array.isArray(row.readback.alerts)) same(row.readback.alerts, [{ item_id: step.itemId, email: accepted.input.email, target_minor: 125 }], "Native write/rejection store mismatch");
        else block("Independent store readback contents unavailable");
      } else need(!posts.length, "Unexpected native write");
      if (!step.input && (["initial", "missing", "reset", "return"].includes(step.kind) || step.kind === "navigate" || !profile.js)) need(row.requests.some((r) => r.method === "GET"
        && r.status === (step.kind === "missing" ? 404 : 200) && navigationDestination(r, { app, architecture: e.architecture, js: profile.js, form: row.formBefore }) === step.path), "Native navigation receipt missing");
      need(!row.errors.length && !row.requests.some((r) => (r.failure || !r.completed || r.status === null) && !r.intentionallyDisabledPreload), "Native request/error failure");
    } catch (error) { semanticFailures.push(error.message); need(!e.functionalChecksPassed && row.failures.length > 0, `Stored native pass contradicts raw requests: ${error.message}`); }
    if (row.resources) {
      resource(row.resources); same(row.resources.scriptExecutionEnabled, profile.js, "Resource JS configuration differs from profile");
      same(row.retired, retired(previous, row.resources), "Retirement summary differs from raw resource ledger"); previous = row.resources;
    } else block("Native step resource ledger missing");
    allFunctional &&= !row.failures.length;
  }
  same(e.domChecksPassed, e.steps.length === profile.steps.length && domPass, "DOM aggregate differs from raw steps");
  const native = nativeFailures(app, profile, e.steps);
  if (native.length) need(!e.functionalChecksPassed && e.failures.length > 0, "Native architecture failures hidden by functional flag");
  if (!e.mutationProbes) { block("Native mutation/isolation observations missing"); allFunctional = false; }
  else {
    const m = e.mutationProbes;
    need(list(m.failures) && Array.isArray(m.attempts), "Malformed mutation probe ledger");
    if (!m.failures.length) {
      const enhanced = app === "leptos" && profile.js;
      if (enhanced) need(leptosActionProbesProved(m, profile), "Missing or invalid Leptos server-action rejection probes");
      else same(m.attempts.map((a) => a.kind), fallbackProbeKinds, "Missing/duplicate mutation rejection probes");
      for (const read of [m.otherContext?.before, m.otherContext?.after]) if (read?.outcome === "read" && Array.isArray(read.alerts)) same(read.alerts, [], "Other context starts nonempty or mutation state crossed contexts");
      if (!enhanced && m.before?.outcome === "read" && Array.isArray(m.before.alerts)) same(m.before.alerts, expectedMutationBaseline(profile), "Mutation baseline differs from independently observed accepted store");
      for (const row of m.attempts) {
        need(!row.failure && row.method === "POST" && (row.kind === "no-record" ? [404] : [400, 403, 419, 422]).includes(row.status), "Mutation probe did not reject");
        if (row.readback?.outcome === "read" && Array.isArray(row.readback.alerts) && Array.isArray(m.before?.alerts)) same(row.readback.alerts, m.before.alerts, "Rejected mutation changed store");
      }
    }
    allFunctional &&= !m.failures.length;
  }
  if (e.functionalChecksPassed) need(allFunctional && !native.length && !semanticFailures.length, "Functional summary contradicts raw native observations");
  const c = e.nativeCleanup;
  const navigation = e.documentNavigationProof === undefined ? null : replayDocumentNavigation(e, profile, settings);
  if (navigation) {
    same(e.documentNavigationProof, navigation, "Stored document navigation proof differs from native receipts");
    if (navigation.outcome !== "proved") block(`Native document navigation unproved: ${navigation.reason}`);
  }
  const jsNavigation = e.jsDocumentNavigationProof === undefined ? null : replayJSReplacement(e, profile, settings);
  const leptos = app === "leptos" && profile.js ? replayLeptosDocumentResources(e, profile, settings, app) : null;
  const svelteKit = app === "sveltekit" && profile.js ? replaySvelteKitDocumentResources(e, profile, settings, app) : null;
  const hotwire = app === "rails" && profile.js ? replayHotwireDocumentResources(e, profile, settings, app) : null;
  const livewire = app === "laravel" && profile.js ? replayLivewireDocumentResources(e, profile, settings, app) : null;
  let provedActions = jsNavigation;
  if (jsNavigation) {
    same(e.jsDocumentNavigationProof, jsNavigation, "Stored JS document replacement proof differs from native receipts");
  }
  if (profile.js && cell.outcome === "captured" && e.steps.some((row) => row.retired?.owned === null))
    need(jsNavigation?.outcome === "proved", "Captured JS replacement lacks native proof");
  if (cell.outcome === "captured") {
    if (app === "astro" && profile.js)
      need(jsNavigation?.astroDocumentResources?.length === profile.steps.length, "Astro document registration proof unavailable");
    else if (app === "nuxt" && profile.js)
      need(jsNavigation?.nuxtDocumentResources?.length === profile.steps.length && jsNavigation.cleanup,
        "Nuxt document registration and retirement proof unavailable");
    else if (leptos) need(leptos.actions.length === profile.steps.length, "Leptos Window listener proof unavailable");
    else if (svelteKit) need(svelteKit.actions.length === profile.steps.length, "SvelteKit document registration proof unavailable");
    else if ((usesReplacementDocumentResources(app) || usesReplacementDocumentResources(e.architecture)) && profile.js)
      need(jsNavigation?.replacementDocumentResources?.length === profile.steps.length, "Document resource proof unavailable");
    else if (hotwire) {
      need(hotwire.actions.length === profile.steps.length && hotwire.cleanup, hotwire.reason ?? "Hotwire resource proof unavailable");
      need(jsNavigation?.outcome === "proved", "Hotwire document replacement proof unavailable");
    }
    else if (livewire) need(livewire.actions.length === profile.steps.length && livewire.cleanup, "Livewire document registration proof unavailable");
    else for (const row of e.steps) if (row.resources)
      need(Object.values(row.resources.unattributed).every((n) => n === 0)
        || accountsForActionResources(jsNavigation, row.action.id), "Captured case retains unattributed native resources");
  }
  const replaced = navigation?.outcome === "proved" || jsNavigation?.outcome === "proved" && jsNavigation.cleanup;
  if (c !== null && c !== undefined) need(object(c) && ["observed", "failed", "unsupported"].includes(c.outcome) && list(c.failures), "Malformed native cleanup outcome");
  if (c?.before && c.after) { resource(c.before); resource(c.after); same(c.retired, retired(c.before, c.released ?? c.after), "Cleanup retirement differs from raw ledger"); }
  if (c?.released) resource(c.released);
  if (e.cleanup?.nativePageScope !== undefined) same(e.cleanup.nativePageScope, c ?? null, "Harness/native cleanup sidecars differ");
  const retainedFailure = nativeProof?.allowObservedCleanupFailure === true && profile.js && cell.outcome === "failed"
    && retainedCleanupFailure(e, e.steps.at(-1), profile, records, nativeProof.domObservers);
  const observedLandingFailure = nativeProof?.allowObservedCleanupFailure === true && profile.js && cell.outcome === "unsupported"
    && cell.qualificationPassed === false && jsNavigation?.outcome === "unknown" && e.functionalChecksPassed === true
    && e.domChecksPassed === true && !e.failures.length && e.cleanup?.contextClosed === true;
  const homeTail = observedLandingFailure && nativeProof.lateHomes?.has(`${app}/${profile.key}`) && replayLateHomeTail(e, settings.maxCleanupMs);
  const home = homeTail?.network && replayJSReplacement(e, profile, settings, { lateHome: homeTail });
  const lateFailure = home?.outcome === "proved" && home.cleanup;
  const canceledHome = observedLandingFailure && app === "corten" && !e.lateHomeTail
    && replayJSReplacement(e, profile, settings, { observedLandingCancellation: true });
  const diagnosedCancellation = canceledHome?.outcome === "proved" && canceledHome.cleanup && canceledHome.landingCancellation;
  const canceledFailure = diagnosedCancellation && nativeProof.closedCancellations?.has(`${app}/${profile.key}`);
  if (diagnosedCancellation && !canceledFailure) block(oldHomeCancellation);
  let replacementResourcesProved = false;
  if (lateFailure || canceledFailure) {
    provedActions = lateFailure ? home : canceledHome;
    const exactResources = usesReplacementDocumentResources(app);
    const replacementResources = lateFailure && exactResources
      && isDeepStrictEqual(provedActions.replacementDocumentResources, profile.steps.map((step) => step.id));
    const documentBound = (action) => replacementResources || provedActions.cortenDocumentResources?.includes(action);
    const earlyFailure = (sample, documentBound = false) => !sample
      || resourceFailure(documentBound ? { ...sample, unattributed: {} } : sample);
    if ((exactResources && !replacementResources) || earlyFailure(e.resourceBaseline)
      || earlyFailure(c.before, replacementResources || Boolean(provedActions.cortenDocumentResources))
      || e.steps.some((row) => [row.resourcesAtDOM, row.resources].some((sample) => earlyFailure(sample, documentBound(row.action.id))))
      || e.steps.some((row) => row.lifecycleFailures.length || (row.retired?.owned
        ? Object.values(row.retired.owned).some(Boolean) : row.retired?.owned === null && !provedActions.actions.includes(row.action.id))))
      block("Observed landing failure cannot cover an earlier native resource failure");
    else replacementResourcesProved = replacementResources;
  }
  if (retainedFailure) {
    nativeProof.domObservers?.add(c.probe.observer);
    nativeProof.domObservers?.add(c.dom.observer);
    const earlier = [e.resourceBaseline, ...e.steps.flatMap((row) => [row.resourcesAtDOM, row.resources])];
    if (earlier.some((sample) => sample && resourceFailure(sample))
      || e.steps.some((row) => row.lifecycleFailures.length || (row.retired?.owned
        ? Object.values(row.retired.owned).some(Boolean) : row.retired?.owned === null && !row.platformRetirement)))
      block("Final cleanup cannot cover an earlier native resource failure");
  }
  if (retainedFailure && !jsNavigation && e.steps.some((row) => row.platformRetirement || row.retired?.owned === null))
    block("Native JS document replacement proof unavailable");
  // Keep the saved strict proof above. For the failed v2 disposition, recheck the earlier actions separately.
  if (retainedFailure && jsNavigation?.outcome === "unknown")
    provedActions = replayJSReplacement(e, profile, settings, { observedCleanupFailure: true });
  if (jsNavigation && provedActions.outcome !== "proved") block(`Native JS document replacement unproved: ${jsNavigation.reason}`);
  if ((!replaced && !retainedFailure && !lateFailure && !canceledFailure && (c?.outcome !== "observed" || !c?.probe || !c?.dom)) || e.cleanup?.contextClosed !== true)
    block("Native closed-scope DOM/probe cleanup proof unavailable");
  if (c?.outcome === "observed") {
    need(c.probe && c.dom && c.retired?.probeAvailable && c.retired.owned, "Claimed native cleanup lacks fresh observations");
    need(!lacksLivewireRetirement(c, e.steps.at(-1)?.dom, { app, js: profile.js, architecture: e.architecture }, settings.observationMs),
      missingLivewireRetirement);
    counts(c.probe.afterResources); counts(c.retired.owned); counts(c.probe.owned);
    need([...Object.values(c.probe.afterResources), ...Object.values(c.retired.owned), ...Object.values(c.probe.owned)].every((n) => n === 0), "Claimed cleanup retains resources");
    const documentResources = leptos ?? svelteKit ?? hotwire ?? livewire;
    need(c.retired.connected === false && c.retired.scope === c.before?.scope && c.probe.scope === c.before.scope
      && (documentResources ? documentResources.cleanup : Object.values(c.after.unattributed).every((n) => n === 0)) && !c.after.unsupported.length,
    "Claimed cleanup lacks attributed native retirement");
    need(finite(c.navigation?.at) && c.before.at <= c.navigation.at && c.navigation.at <= c.after.at
      && c.after.at <= c.released?.at && c.released.at <= c.probe.at, "Cleanup observation boundaries out of order");
    need(hash.test(c.probe.beforeSha256) && c.probe.beforeSha256 === c.probe.immediateSha256 && c.probe.beforeSha256 === c.probe.afterSha256
      && finite(c.probe.at) && c.probe.afterAt - c.probe.at >= settings.observationMs, "Claimed cleanup lacks bounded unchanged-DOM evidence");
    same(c.probe.requests, [], "Cleanup probe emitted requests"); same(c.probe.errors, [], "Cleanup probe emitted errors");
  }
  const requestProof = reconcileRequests(e, navigation, jsNavigation);
  if (e.requestLedger !== undefined) requests(e.requestLedger); else block("Final raw browser request ledger unavailable");
  if (e.requestLedgerEndedAt === null || e.requestLedgerEndedAt === undefined) block("Final browser request ledger boundary unavailable");
  else need(finite(e.requestLedgerEndedAt) && e.requestLedgerEndedAt >= latestObservation, "Final browser request boundary predates retained observations or is malformed");
  if (e.requestReconciliation !== undefined) same(e.requestReconciliation, requestProof, "Stored final request reconciliation differs from raw ledger");
  else block("Final request reconciliation not retained by producer");
  if (!lateFailure && !canceledFailure && requestProof.outcome !== "reconciled") block(`Final request coverage unknown: ${requestProof.reasons.join("; ")}`);
  const upstream = reconcileUpstream(e.upstreamLedger, { source: profile.source, actions: profile.steps.map((s) => s.id),
    steps: profile.steps.map((action) => ({ action, requests: e.steps.find((s) => s.action.id === action.id)?.requests ?? [] })), observationMs: settings.observationMs });
  if (e.upstreamLedger !== undefined) {
    const ledger = e.upstreamLedger;
    need(ledger?.schema === "native-browser-upstream-ledger/v1" && Array.isArray(ledger.phases), "Malformed final upstream ledger");
    for (const sample of [ledger.baseline, ...ledger.phases.flatMap((p) => [p.before, p.after]), ledger.terminal].filter((s) => s !== null && s !== undefined)) {
      need(object(sample) && finite(sample.startedAt) && finite(sample.finishedAt) && sample.finishedAt >= sample.startedAt
        && (sample.error === null || text(sample.error)), "Malformed upstream sample");
      if (sample.snapshot) {
        need(sample.snapshot.schema === "native-browser-upstream-counters/v1" && text(sample.snapshot.ledger) && Array.isArray(sample.snapshot.events), "Malformed upstream snapshot");
        for (const event of sample.snapshot.events) need(text(event.request) && text(event.id) && finite(event.started) && [200, 404].includes(event.status)
          && [event.completed, event.cancelled].every((t) => t === null || finite(t) && t >= event.started) && !(event.completed !== null && event.cancelled !== null), "Malformed upstream native terminal receipt");
      }
    }
  } else block("Final upstream ledger unavailable");
  if (e.upstreamReconciliation !== undefined) same(e.upstreamReconciliation, upstream, "Stored final upstream reconciliation differs from raw receipts");
  else block("Final upstream reconciliation not retained by producer");
  if (upstream.outcome !== "reconciled") block(`Final upstream coverage unknown: ${upstream.reasons.join("; ")}`);
  else {
    for (const row of e.steps) { const { phase, ...delta } = upstream.phases.find((p) => p.phase === row.action.id); same(row.upstream, delta, "Action upstream summary differs from terminal ledger"); }
    for (const [phase, value] of [["mutation-probes", e.mutationProbes], ["cleanup", c]]) if (value?.upstream) { const { phase: name, ...delta } = upstream.phases.find((p) => p.phase === phase); same(value.upstream, delta, "Probe/cleanup upstream summary differs from terminal ledger"); }
  }
  let noJS = null, retirement = [];
  if (e.platformLifecycle) {
    const j = e.platformLifecycle;
    need(j.schema === "native-browser-platform-lifetimes/v2" && Array.isArray(j.events)
      && j.events.every((v) => object(v) && text(v.event) && finite(v.receivedAt))
      && Array.isArray(j.realms) && j.realms.every((v) => object(v) && text(v.realm)), "Malformed native platform journal");
    same(j.contextConfiguration?.javaScriptEnabled, profile.js, "Native context JS configuration differs from profile");
    same(j.contextConfiguration?.hotwireHome, app === "rails" && profile.js ? true : undefined, "Native Hotwire Home observation differs from app/profile");
    same(j.contextConfiguration?.livewireHome, app === "laravel" && profile.js ? true : undefined, "Native Livewire Home observation differs from app/profile");
    retirement = e.steps.filter((s) => s.platformRetirement).map((s) => ({ action: s.action.id,
      proof: validatePlatformRetirement(j, { ...s.platformRetirement, observationMs: settings.observationMs }) }));
    if (e.platformRetirementProofs !== undefined) same(e.platformRetirementProofs, retirement, "Stored retirement proofs differ from native receipts");
    else block("Native retirement proofs unavailable");
    if (c?.before?.realm !== c?.after?.realm && c?.navigation) {
      const proof = validatePlatformRetirement(j, { realm: c.before.realm, retiredAt: c.navigation.at, observationMs: settings.observationMs });
      if (e.platformCleanupProof !== undefined) same(e.platformCleanupProof, proof, "Stored cleanup proof differs from native receipts");
      else block("Native platform cleanup proof unavailable");
      if (proof.outcome !== "proved" && !lateFailure) block("Native platform cleanup receipts remain unknown/failed");
    }
    if (!profile.js) { noJS = classifyNoJSRequests(j); if (e.noJSRequestProof !== undefined) same(e.noJSRequestProof, noJS, "Stored no-JS proof differs from native receipts"); else block("Native no-JS classification unavailable"); if (noJS.outcome !== "classified") block("Native no-JS coverage remains unknown"); }
    if (retirement.some((r) => r.proof.outcome !== "proved") && (!lateFailure
      || e.steps.some((s) => s.platformRetirement && validatePlatformRetirement(homeTail.retirementJournal,
        { ...s.platformRetirement, observationMs: settings.observationMs }).outcome !== "proved"))) block("Native realm retirement remains unknown/failed");
    const lifetime = nativeProof?.lifetimes.get(`${app}/${profile.key}`);
    if (profile.js && !retirement.length && !e.platformCleanupProof && lifetime?.peer.status !== "verified") block("No native realm-retirement network replay boundary retained for this JS cell");
    if (lifetime?.workers.status !== "verified" && (j.coverage?.workerNetwork !== true || j.coverage?.sharedWorkerOwnership !== true)) block("Native worker-network/ownership coverage unproved; no zero inferred");
    if (lifetime?.peer.status !== "verified" && j.coverage?.serverSocketPeerClosure !== true) block("Native server-peer closure unproved");
  } else block("Native platform lifecycle journal unavailable");
  const p = e.provenance, image = summary.images[app];
  if (!p) block("Native process provenance unavailable");
  else {
    need(/^[a-f0-9]{64}$/.test(p.containerId) && p.imageId === image?.id && text(p.startedAt) && p.source === profile.source && typeof p.stillSameProcess === "boolean", "Malformed/inconsistent native container provenance");
    same(p.configuration, { cpus: 1, memoryBytes: 2 ** 30, marketplaceSource: profile.source, fixtureSha256: summary.fixtureSha256 }, "Native container configuration mismatch");
    if (!p.stillSameProcess) block("Native process continuity failed");
  }
  const qualified = !e.failures.length && !e.gaps.length && (c?.outcome === "observed" || replaced);
  if (qualified) need(e.functionalChecksPassed === true && e.domChecksPassed === true, "Positive native cell lacks functional/DOM proof");
  const outcome = e.failures.length ? "failed" : qualified ? "captured" : "unsupported";
  same(cell.outcome, outcome, "Cell outcome differs from native failures/gaps/cleanup");
  // Runner can downgrade a captured case when clean image labels are unavailable.
  same(cell.qualificationPassed, qualified && image?.imageSourceVerified === true, "Cell qualification flag differs from raw outcome/image");
  const explained = new Set();
  if (lateFailure || canceledFailure) {
    semanticFailures.push(lateFailure ? lateHomeFailure : oldHomeCancellation);
    for (const reason of [...c.failures, ...requestProof.reasons, jsNavigation.reason]) explained.add(reason);
    for (const row of e.steps) if (row.retired?.owned === null && provedActions.actions.includes(row.action.id)) explained.add(row.retired.reason);
    if (replacementResourcesProved) explained.add("Document resource proof unavailable");
    if (e.steps.every((row) => !Object.values(row.resources?.unattributed ?? {}).some(Boolean)
      || provedActions.cortenDocumentResources?.includes(row.action.id)))
      explained.add("Native resources without provable marketplace ownership remain in the document-start ledger");
  }
  if (retainedFailure) {
    semanticFailures.push(retainedResourcesFailure);
    explained.add(retainedResourcesFailure);
    if (provedActions?.outcome === "proved" && jsNavigation?.outcome === "unknown") {
      explained.add(jsNavigation.reason);
      for (const row of e.steps) if (row.retired?.owned === null && provedActions.actions.includes(row.action.id)) explained.add(row.retired.reason);
    }
  }
  if (e.gaps.some((gap) => !explained.has(gap)) || e.failures.length && (!nativeProof || !semanticFailures.length))
    block("Native case retains failures or evidence gaps");
  return { requestOutcome: lateFailure || canceledFailure ? "reconciled" : requestProof.outcome, upstreamOutcome: upstream.outcome, retirement: retirement.map((r) => ({ action: r.action, outcome: r.proof.outcome })), noJS: noJS?.outcome ?? null,
    ...(nativeProof ? { semanticFailures, completeActions: e.steps.length === profile.steps.length } : {}) };
}

/** folder is repo-relative or an absolute local folder, never relative to caller cwd. */
export function validateSaved(input = {}) {
  try {
    exactKeys(input, ["folder", "round", "commit"], "Exactly folder, round and commit are required");
    const folder = resolve(repo, localPath(input.folder));
    if (existsSync(join(folder, "native-evidence"))) return validateNativeV2(input);
  } catch { /* The legacy parser returns its established invalid diagnostic. */ }
  return replaySaved(input);
}

export function validateContextReceipts(contexts, terminal, execution) {
  need(Array.isArray(contexts) && contexts.length <= 1000, "Malformed native context inventory");
  const { executionWindow, processWindows } = execution.monotonic ?? execution;
  const ids = new Set(); let complete = true;
  for (const c of contexts) {
    exactKeys(c, ["id", "role", "app", "case", "source", "javaScriptEnabled", "createStartedAt", "createdAt", "closeStartedAt", "closeEventAt", "closeCompletedAt", "absentAfter"], "Unknown context receipt");
    need(text(c.id) && !ids.has(c.id), "Duplicate/missing native context identity"); ids.add(c.id);
    need(["application", "ssr-parser", "mutation-other"].includes(c.role) && candidates.includes(c.app) && [null, "api", "fixture"].includes(c.source), "Unknown native context role/source");
    need(nativeCaseSources.has(c.case), "Unknown native context case");
    same(c.javaScriptEnabled, c.role === "application" ? nativeCaseJS.get(c.case) : false, "Native context JS configuration differs from fixed role/case");
    if (c.source === null) complete = false;
    else same(c.source, nativeCaseSources.get(c.case), "Native context source differs from fixed case");
    const windows = processWindows.filter((w) => w.app === c.app && w.case === c.case);
    if (windows.length !== 1) { complete = false; continue; }
    const times = [windows[0].startedAt, c.createStartedAt, c.createdAt, c.closeStartedAt, c.closeEventAt, c.closeCompletedAt, windows[0].endedAt];
    if (!times.every(finite) || !times.every((v, i) => !i || times[i - 1] <= v) || c.absentAfter !== true) complete = false;
  }
  if (!terminal) return false;
  exactKeys(terminal, ["closeStartedAt", "contextsBefore", "disconnectedAt", "closeCompletedAt", "connectedAfter"], "Unknown native browser terminal receipt");
  const times = [executionWindow.startedAt, terminal.closeStartedAt, terminal.disconnectedAt, terminal.closeCompletedAt, executionWindow.endedAt];
  return complete && Array.isArray(terminal.contextsBefore) && terminal.contextsBefore.length === 0 && terminal.connectedAfter === false
    && times.every(finite) && times.every((v, i) => !i || times[i - 1] <= v);
}

function participantSource(snapshot, caseKey) {
  need(nativeCaseSources.has(caseKey), "Unknown native application case");
  const actualSource = snapshot?.env?.filter(([key]) => key === "MARKETPLACE_SOURCE") ?? [];
  if (!actualSource.length) return false;
  need(actualSource.length === 1, "Ambiguous native workload source");
  if (typeof actualSource[0][1] !== "string") return false;
  same(actualSource[0][1], nativeCaseSources.get(caseKey), "Native workload source differs from fixed case");
  return true;
}

export function validateExecutionSources(events) {
  let complete = true;
  for (const e of events) if (e.event === "participant" && e.role === "application")
    if (!participantSource(e.snapshot, e.case)) complete = false;
  return complete;
}

export function validateCaseParticipant(app, caseKey, evidence, execution) {
  const participants = execution.participants.filter((p) => p.role === "application" && p.app === app && p.case === caseKey);
  const windows = execution.processWindows.filter((w) => w.app === app && w.case === caseKey);
  if (!participants.length || !windows.length || !evidence.provenance) return false;
  need(participants.length === 1 && windows.length === 1, "Ambiguous application participant/window");
  const participant = participants[0], window = windows[0], p = evidence.provenance;
  need(nativeCaseSources.has(caseKey), "Unknown native application case");
  const expectedSource = nativeCaseSources.get(caseKey);
  if (p.source === undefined || p.source === null) return false;
  same(p.source, expectedSource, "Journey source differs from fixed case");
  same([p.containerId, p.imageId], [participant.id, participant.imageId], "Journey differs from original execution participant");
  if (!participant.terminal || !participant.window) return false;
  if (!participantSource(participant.terminal, caseKey)) return false;
  need(participant.window.startedAt <= window.startedAt && window.endedAt <= participant.window.endedAt, "Browser window outside application participant");
  if (p.stillSameProcess) need(participant.terminal.state.Running === true && participant.terminal.state.StartedAt === p.startedAt
    && participant.terminal.restartCount === 0, "Journey process continuity contradicts native terminal participant");
  return true;
}

// The bench lock (the binding parser's compiler) is proved here; the handoff keeps the root lock.
export function nativeToolIdentities(tools, canonicalLock, canonicalBenchLock) {
  need([tools?.node, tools?.browser, tools?.lockSha256, tools?.benchLockSha256, canonicalLock, canonicalBenchLock]
    .every((v) => typeof v === "string" && hash.test(v)), "Missing native tool/lock identity");
  same(tools.lockSha256, canonicalLock, "Native tool lock differs from immutable source");
  same(tools.benchLockSha256, canonicalBenchLock, "Native bench tool lock differs from immutable source");
  return { node: tools.node, browser: tools.browser, lockSha256: tools.lockSha256 };
}

export { reconcileNativeNetwork } from "./ledger.mjs";

// This checks observational identities only; the installed leaf decodes reads.
// Missing linkage stays unknown, while contradictory retained linkage rejects.
export function validateDOMIdentity(dom, row, evidence, context, caseKey, observers, parser = false, verifiedNetwork = null) {
  if (!dom?.responseEvidence || !context || !dom.readInterval || !dom.readWindow || !finite(evidence.clock?.timeOrigin)) return null;
  need(context.role === (parser ? "ssr-parser" : "application") && context.case === caseKey, "Wrong native DOM context role/case");
  same(dom.context, context.id, "Native DOM context differs");
  if (parser) need(context.id !== evidence.context && context.javaScriptEnabled === false && dom.scope !== row.dom?.scope, "Independent parser reused application scope/context");
  else same(context.id, evidence.context, "DOM differs from application context");
  need(text(dom.observer) && !observers.has(dom.observer), "Reused native DOM observer"); observers.add(dom.observer);
  const epoch = (at) => evidence.clock.timeOrigin + at;
  const start = row.resourcesAtDOM?.at, end = row.resources?.at;
  if (![start, end, context.createdAt, context.closeStartedAt, dom.readWindow.startedAt, dom.readWindow.finishedAt,
    dom.readInterval.startedAt, dom.readInterval.finishedAt].every(finite)) return null;
  const times = [Math.floor(epoch(start)), dom.readWindow.startedAt, dom.readInterval.startedAt,
    dom.readInterval.finishedAt, dom.readWindow.finishedAt, Math.ceil(epoch(end))];
  need(times.every((v, i) => !i || times[i - 1] <= v), "Native DOM read outside bounded action window");
  need(context.createdAt <= times[1] && times[4] <= context.closeStartedAt, "Native DOM read outside context lifetime");
  same(dom.url?.path, row.action.path, "Native DOM route differs from action");
  const j = evidence.platformLifecycle, origin = dom.originatingResponse;
  if (!origin || !j?.events || !j.realms) return null;
  const network = verifiedNetwork ?? reconcileNativeNetwork(evidence); if (network.outcome !== "reconciled") return null;
  const origins = network.requests.filter((r) => r.dispatch.type === "Document" && r.body?.originId === origin.requestId);
  need(origins.length === 1, "Missing/ambiguous originating native document");
  const { dispatch: d, response, terminal, body } = origins[0];
  same(origin.sha256, body.bodySha256, "Native DOM originating body differs");
  need(terminal.event === "Network.loadingFinished" && epoch(body.receivedAt) <= times[2] + 1, "Native document body follows DOM read");
  const commits = j.events.filter((e) => e.event === "Page.frameNavigated" && e.frame === d.frame && e.loader === d.loader && e.path === d.path);
  need(commits.length === 1 && d.receivedAt <= commits[0].receivedAt && commits[0].receivedAt <= terminal.receivedAt, "Document lacks unique native commit");
  const realms = j.realms.filter((v) => v.realm === row.resourcesAtDOM.realm);
  need(realms.length === 1 && realms[0].frame === d.frame && realms[0].loader === d.loader, "Originating document differs from DOM native realm");
  const realm = realms[0], created = j.events.filter((e) => e.event === "Runtime.executionContextCreated" && e.uniqueId === realm.uniqueId);
  need(text(realm.uniqueId) && Number.isInteger(realm.context) && created.length === 1 && created[0].context === realm.context && created[0].frame === realm.frame && created[0].default === true
    && epoch(created[0].receivedAt) <= times[2] + 1, "Native DOM unique context creation unavailable");
  need(!j.events.some((e) => epoch(e.receivedAt) <= times[3] && e.receivedAt >= created[0].receivedAt
    && (e.event === "Runtime.executionContextDestroyed" && (e.uniqueId === realm.uniqueId || e.context === realm.context)
      || e.event === "Runtime.executionContextsCleared" || e.event === "Page.frameDetached" && e.frame === realm.frame)), "Native DOM context destroyed before read completed");
  if (parser) {
    same([dom.requestId, dom.responseSha256, dom.status], [body.originId, body.bodySha256, response.status], "Parser differs from original document response");
  } else {
    same(dom.scope, row.resourcesAtDOM.scope, "Native DOM/resource scope differs");
    need(j.documents?.filter((v) => v.observer === dom.observer && v.scope === dom.scope && v.realm === realm.realm && v.frame === d.frame && v.loader === d.loader).length === 1,
      "Native DOM observer lacks matching lifecycle document");
  }
  return { observer: dom.observer, context: context.id, case: caseKey, action: row.action.id, scope: dom.scope,
    originatingResponse: { requestId: body.originId, sha256: body.bodySha256 }, readInterval: dom.readInterval, url: dom.url };
}

function nativeDOMDocument(dom, row, evidence, context, parser) {
  const application = evidence.platformLifecycle.realms.find((r) => r.realm === row.resourcesAtDOM.realm);
  if (!parser) return { frameId: application.frame, loaderId: application.loader };
  const p = dom.parserNative;
  if (!p?.before || !p.after || !p.lifecycle) return null;
  exactKeys(p, ["before", "after", "lifecycle"], "Unknown parser native document receipt");
  const j = p.lifecycle, epoch = (at) => evidence.clock.timeOrigin + at;
  need(j.schema === "native-browser-platform-lifetimes/v2" && j.contextConfiguration?.javaScriptEnabled === false
    && j.coverage?.runtime === true && j.coverage?.pageFrames === true && Array.isArray(j.events) && Array.isArray(j.realms)
    && Array.isArray(j.documents) && j.observationFailures?.length === 0, "Parser native document observation incomplete");
  need(j.target?.type === "page" && text(j.target.context) && j.target.context !== evidence.platformLifecycle.target?.context,
    "Parser native target reused application context");
  need(p.before.scriptExecutionEnabled === false && p.after.scriptExecutionEnabled === false, "Parser resource JS configuration differs");
  same([p.before.realm, p.before.scope], [p.after.realm, p.after.scope], "Parser native document changed during read");
  same(p.before.scope, dom.scope, "Parser native scope differs from DOM read");
  const times = [Math.floor(epoch(p.before.at)), dom.readWindow.startedAt, dom.readInterval.startedAt,
    dom.readInterval.finishedAt, dom.readWindow.finishedAt, Math.ceil(epoch(p.after.at))];
  need(times.every((v, i) => finite(v) && (!i || times[i - 1] <= v)) && context.createdAt <= times[0]
    && times.at(-1) <= context.closeStartedAt + 1, "Parser native document outside bounded read/context window");
  need(j.events.length <= 100000 && j.events.every((e, i) => finite(e.receivedAt) && context.createdAt <= epoch(e.receivedAt) + 1
    && epoch(e.receivedAt) <= context.closeStartedAt + 1 && (!i || j.events[i - 1].receivedAt <= e.receivedAt)), "Parser native event chronology differs");
  const realms = j.realms.filter((r) => r.realm === p.before.realm);
  need(realms.length === 1, "Parser native realm is missing/ambiguous");
  const realm = realms[0];
  need(text(realm.frame) && text(realm.loader) && text(realm.uniqueId) && Number.isInteger(realm.context)
    && realm.frame !== application.frame && realm.uniqueId !== application.uniqueId && finite(realm.observedAt)
    && realm.observedAt <= p.before.at, "Parser native document reused application frame/realm");
  const created = j.events.filter((e) => e.event === "Runtime.executionContextCreated" && e.uniqueId === realm.uniqueId);
  need(created.length === 1 && created[0].context === realm.context && created[0].frame === realm.frame && created[0].default === true
    && created[0].receivedAt <= realm.observedAt, "Parser lacks its own native default context");
  const commits = j.events.filter((e) => e.event === "Page.frameNavigated" && e.frame === realm.frame && e.receivedAt <= p.before.at);
  need(commits.length === 1 && commits[0].loader === realm.loader && commits[0].path === dom.url.path, "Parser lacks its own native document commit");
  need(!j.events.some((e) => e.receivedAt >= created[0].receivedAt && e.receivedAt <= p.after.at
    && (e.event === "Runtime.executionContextsCleared" || e.event === "Runtime.executionContextDestroyed" && (e.uniqueId === realm.uniqueId || e.context === realm.context)
      || e.event === "Page.frameDetached" && e.frame === realm.frame || e.event === "Page.frameNavigated" && e.frame === realm.frame && e.loader !== realm.loader)),
  "Parser native document destroyed/replaced during read");
  const docs = j.documents.filter((d) => d.observer === dom.observer);
  need(docs.length === 1 && docs[0].scope === dom.scope && docs[0].realm === realm.realm && docs[0].frame === realm.frame && docs[0].loader === realm.loader
    && docs[0].path === dom.url.path && docs[0].identityObservation?.uniqueId === realm.uniqueId
    && finite(docs[0].identityObservation.startedAt) && finite(docs[0].identityObservation.finishedAt)
    && p.after.at <= docs[0].identityObservation.startedAt && docs[0].identityObservation.startedAt <= docs[0].identityObservation.finishedAt
    && epoch(docs[0].identityObservation.finishedAt) <= context.closeStartedAt + 1, "Parser current document/scope identity unavailable");
  const origin = evidence.platformLifecycle.events.find((e) => e.event === "native-document-body" && e.originId === dom.originatingResponse.requestId);
  same(docs[0].identityObservation.documentSha256, origin.urlSha256, "Parser native URL differs from originating response");
  return { frameId: realm.frame, loaderId: realm.loader };
}

export function replayDOMObservation(reader, dom, row, evidence, context, caseKey, observers, parser = false, verifiedNetwork = null) {
  const identity = validateDOMIdentity(dom, row, evidence, context, caseKey, observers, parser, verifiedNetwork);
  const nativeDocument = identity ? nativeDOMDocument(dom, row, evidence, context, parser) : null;
  if (!identity || !nativeDocument) {
    // Retained bytes still belong to the attempt, but without the native link
    // they cannot attest a DOM model or qualify this cell.
    if (dom?.responseEvidence?.body) reader.read(dom.responseEvidence.body);
    return null;
  }
  return replayDOMProjection(reader, dom, row, identity, nativeDocument);
}

function replayDOMProjection(reader, dom, row, identity, nativeDocument) {
  const receipt = dom.responseEvidence;
  same(receipt.type, "public-browser-dom-observation", "Native DOM requires installed browser projection");
  const response = replayResponse(reader, receipt, identity, nativeDocument);
  same([response.page, response.error?.text ?? null, response.articleCount, response.extractionComplete],
    [dom.page, dom.error, dom.articleCount, dom.extractionComplete], "Native DOM model differs from typed public transcript");
  if (response.extractionComplete) same(response.kind, row.action.kind === "missing" ? "missing-item" : "page", "Typed DOM kind differs from fixed action");
  return response;
}

// The sealed row owns this transcript, not a native document identity.
function replayUnboundDOM(reader, dom, row, caseKey) {
  if (dom?.responseEvidence == null) return;
  replayDOMProjection(reader, dom, row, { observer: dom.observer, context: dom.context, case: caseKey, action: row.action.id, scope: dom.scope,
    originatingResponse: dom.originatingResponse, readInterval: dom.readInterval, url: dom.url });
}

export function replayLiveInputs(reader, ref, sourceReceipt) {
  const rows = reader.json(ref), expected = sourceReceipt.files;
  need(Array.isArray(rows) && rows.length === expected.length, "Incomplete executable source inventory");
  rows.forEach((r, i) => {
    exactKeys(r, ["path", "body", "canonicalSha256"], "Unknown live executable source receipt");
    same([r.path, r.canonicalSha256], [expected[i].path, expected[i].sha256], "Executable input/source identity mismatch");
    const body = reader.read(r.body), text = body.toString("utf8");
    need(sha256(body) === expected[i].sha256 || Buffer.from(text).equals(body)
      && sha256(text.replaceAll("\r\n", "\n")) === expected[i].sha256, "Executed source bytes differ from canonical source");
  });
  return rows;
}

// Only a fixed failed prerequisite with an acknowledged native command can
// explain why no journey was run. A saved reason string is never a witness.
export function replayPrerequisite(cell, app, summary, execution, buildContexts) {
  if (cell.outcome !== "failed" || cell.evidence !== null || cell.qualificationPassed !== false) return null;
  const commands = execution.commands, application = commands.filter((c) => c.role === "application" && c.app === app && c.case === cell.case);
  const builds = commands.filter((c) => c.operation === "build" && c.role === "artifact" && c.app === app && c.case === null);
  if (summary.options.build && summary.builds[app]?.passed === false && buildContexts.has(app)
    && builds.length === 1 && builds[0].code > 0 && application.length === 0)
    return { prerequisite: "native-build-rejected", command: builds[0].seq };
  const create = application.filter((c) => c.operation === "create"), start = application.filter((c) => c.operation === "start");
  if (create.length === 1 && create[0].code > 0 && create[0].id === null && start.length === 0)
    return { prerequisite: "native-create-rejected", command: create[0].seq };
  if (create.length === 1 && create[0].code === 0 && start.length === 1 && start[0].id === create[0].id && start[0].code > 0) {
    const participant = execution.participants.find((p) => p.id === create[0].id && p.role === "application" && p.app === app && p.case === cell.case);
    if (participant?.terminal?.state.Status === "created" && participant.window === null && participant.imageId === summary.images[app]?.id
      && participantSource(participant.terminal, cell.case))
      return { prerequisite: "native-start-rejected", command: start[0].seq };
  }
  return null;
}

export function nativeAttemptCells(replayed, summary) {
  return replayed.map((c) => {
    const selected = summary.options.apps.includes(c.app) && (!summary.options.cases || summary.options.cases.includes(c.case));
    const derived = c.derived, complete = selected && c.blocked.length === 0 && Boolean(derived?.prerequisite || derived?.completeActions);
    const qualified = complete && !derived.prerequisite && summary.cells[c.app].find((r) => r.case === c.case).qualificationPassed === true;
    return { ...c, selected, attemptComplete: complete, qualificationPassed: qualified,
      disposition: !selected ? "not-selected" : !complete ? "proof-missing" : derived.prerequisite ? "observed-prerequisite-failure"
        : qualified ? "qualified" : "observed-target-failure" };
  });
}

async function validateNativeV2(input) {
  const result = { schema: "native-browser-saved-validation/v2", status: "invalid", attemptComplete: false, selectedComplete: false,
    qualificationPassed: false, cleanupComplete: false, expectedExitCode: 1, invalid: [], blocked: [], sources: null, cells: [], inventory: null, hostSubject: null,
    intrinsic: { valid: false, complete: false, passed: false, cleanupPassed: false }, readyForLoad: false };
  const block = (code) => { if (!result.blocked.includes(code)) result.blocked.push(code); };
  try {
    exactKeys(input, ["folder", "round", "commit"], "Exactly folder, round and commit are required");
    need(/^w[1-9]\d*$/.test(input.round) && commitId.test(input.commit), "Explicit native round and commit required");
    const files = savedFiles(input.folder, true), summary = files.json("summary.json"), n = summary.native, reader = openEvidence(files.root);
    const readCell = summary.schema === recordSchema ? cellReader(summary, reader) : (cell) => cell;
    need(n?.schema === "native-browser-run/v2", "Missing v2 producer envelope");
    exactKeys(n, ["schema", "source", "sourceBinding", "inputsBefore", "inputsAfter", "toolsBefore", "toolsAfter", "execution", "targets", "contexts", "browserTerminal", "manifest"], "Unknown native producer envelope field");
    same(n.manifest, reader.manifest, "Producer native manifest differs from sealed namespace");
    same(Object.keys(reader.manifest.records).sort(), ["source", "source-binding", "inputs-before", "inputs-after", "tools-before", "tools-after", "execution", "targets",
      ...Object.keys(summary.builds).filter((app) => summary.builds[app].nativeContext).map((app) => `build-${app}`),
      ...(summary.schema === recordSchema ? candidates.flatMap((app) => summary.cells[app].flatMap((cell, i) => cell.evidence === null ? [] : [cellRecordName(app, i)])) : [])].sort(), "Unknown/missing native record roots");
    const root = (key, record) => { same(n[key], reader.manifest.records[record], `Native root binding differs: ${record}`); return reader.json(n[key]); };
    const sourceReceipt = root("source", "source"), narrow = replaySource(reader, sourceReceipt, input.commit);
    // The core binding covers imported helpers as well as browser/build roots.
    // This fixed local module is never selected by saved input. Like an isolated
    // binding, it requires the exact clean measured HEAD; no historical upgrade.
    const { captureSources } = await import("../workloads/isolated/contract.mjs");
    const binding = captureSources(input.commit); same(root("sourceBinding", "source-binding"), binding, "Canonical execution-source binding differs");
    const sources = { commit: binding.commit, files: binding.files };
    result.sources = sources;
    const sourceMap = new Map(sources.files.map((f) => [f.path, f]));
    for (const file of narrow.files) same(sourceMap.get(file.path), file, "Leaf source differs from broad immutable binding");
    root("inputsBefore", "inputs-before"); root("inputsAfter", "inputs-after");
    const before = replayLiveInputs(reader, n.inputsBefore, binding), after = replayLiveInputs(reader, n.inputsAfter, binding);
    same(before, after, "Executable source inputs changed during native execution");
    const toolsBefore = root("toolsBefore", "tools-before"), toolsAfter = root("toolsAfter", "tools-after");
    const tools = replayTools(reader, toolsBefore); same(replayTools(reader, toolsAfter), tools, "Native tools changed during execution");
    same(toolsBefore, toolsAfter, "Native installed tool/package bytes changed");
    const toolIdentities = nativeToolIdentities(tools, sourceMap.get("package-lock.json")?.sha256, sourceMap.get("bench/package-lock.json")?.sha256);
    same(tools.browser, summary.browser?.executableSha256, "Native browser executable identity differs");
    const targets = root("targets", "targets"); validateTargets({ schema: "native-fullstack-browser-targets/v1", targets });
    same(sha256(JSON.stringify(targets)), summary.targetsSha256, "Bundled target manifest differs from run");
    const executionValue = root("execution", "execution"),
      execution = replayExecution(reader, n.execution, { isolated: summary.options?.isolated === true });
    const removalModes = executionValue.schema === "native-browser-execution/v3";
    need(summary.options?.isolated !== true || removalModes && execution.monotonic, "Missing Browser removal receipts for isolated execution");
    need(!removalModes || summary.qualificationPassed !== true || execution.participants.every((p) => p.removal?.mode === "stopped"),
      "Forced Browser cleanup cannot qualify an isolated run");
    const browserWindows = (execution.monotonic ?? execution).processWindows;
    same([executionValue.task, executionValue.commit], [summary.task, input.commit], "Native execution identity differs");
    need(Date.parse(summary.startedAt) <= execution.executionWindow.startedAt && execution.executionWindow.endedAt <= Date.parse(summary.finishedAt), "Native execution outside producer run");
    for (const reason of execution.blocked) block(`execution:${reason}`);
    const sourcesComplete = validateExecutionSources(executionValue.events);
    if (!sourcesComplete) block("application-source-proof-missing");
    const buildContexts = new Set();
    for (const [app, build] of Object.entries(summary.builds)) {
      if (!build.nativeContext) { block("immutable-build-context-missing"); continue; }
      same(build.nativeContext, reader.manifest.records[`build-${app}`], "Native build root differs");
      replayBuildContext(reader, reader.json(build.nativeContext), input.commit, app);
      buildContexts.add(app);
      if (build.passed) {
        const commands = execution.commands.filter((c) => c.operation === "build" && c.app === app && c.role === "artifact" && c.case === null);
        need(commands.length === 1 && commands[0].code === 0 && commands[0].id === build.originalImageId, "Successful native build lacks original image acknowledgement");
        const image = summary.images[app];
        if (!image || image.id !== build.originalImageId || image.buildContextSha256 !== reader.json(build.nativeContext).body.sha256
          || !image.imageSourceVerified) block("built-image-source-context-unbound");
      }
    }
    const contextsComplete = validateContextReceipts(n.contexts, n.browserTerminal, execution);
    if (!contextsComplete) block("native-context-terminal-incomplete");
    const proof = { files, summary, manifest: reader.manifest, sources, tools, targets, execution, readCell, readbacks: true, responses: true,
      lifetimes: new Map(), lateHomes: new Set(), closedCancellations: new Set(), prerequisites: new Map() };
    const contextIds = new Set(), readIds = new Set(), domObservers = new Set();
    proof.domObservers = domObservers;
    for (const app of candidates) for (const saved of summary.cells[app]) {
      const cell = readCell(saved, app);
      const e = cell.evidence;
      if (!e) {
        const prerequisite = replayPrerequisite(cell, app, summary, execution, buildContexts);
        if (prerequisite) proof.prerequisites.set(`${app}/${cell.case}`, prerequisite);
        continue;
      }
      if (!buildContexts.has(app) || summary.builds[app]?.passed !== true) block("immutable-image-build-proof-missing");
      if (!validateCaseParticipant(app, cell.case, e, execution)) block("application-process-binding-missing");
      const context = n.contexts.find((c) => c.id === e.context && c.role === "application" && c.app === app && c.case === cell.case);
      if (!context || contextIds.has(e.context)) { block("application-context-binding-missing"); proof.readbacks = false; } else contextIds.add(e.context);
      const windows = browserWindows.filter((w) => w.app === app && w.case === cell.case), j = e.platformLifecycle;
      if (windows.length !== 1 || !finite(e.clock?.timeOrigin) || !j || Math.floor(e.clock.timeOrigin + j.boundaries.startedAt) < windows[0].startedAt
        || Math.ceil(e.clock.timeOrigin + j.boundaries.endedAt) > windows[0].endedAt + 1) block("native-case-process-window-unbound");
      const key = `${app}/${cell.case}`, tail = e.lateHomeTail;
      const epoch = (at) => e.clock?.timeOrigin + at;
      if (e.cleanup?.closeStartedAt !== undefined || e.cleanup?.closeCompletedAt !== undefined) {
        const { closeStartedAt, closeCompletedAt } = e.cleanup;
        if (!context || !finite(closeStartedAt) || !finite(closeCompletedAt) || closeStartedAt > closeCompletedAt
          || Math.floor(epoch(closeStartedAt)) !== context.closeStartedAt
          || Math.floor(epoch(closeCompletedAt)) !== context.closeCompletedAt) block("native-context-close-clock-unbound");
      }
      const lateHome = tail && cell.outcome === "unsupported" && context && windows.length === 1
        && epoch(tail.sealedAt) <= context.closeStartedAt + 1 && context.closeCompletedAt <= windows[0].endedAt
        && e.harnessClosedLifecycle?.observationFailures?.every((r) => context.closeStartedAt <= epoch(r.at) + 1
          && epoch(r.at) <= context.closeCompletedAt + 1)
        && Number.isSafeInteger(tail.eventCount) && e.harnessClosedLifecycle?.events?.slice(tail.eventCount).every((r) =>
          context.closeStartedAt <= epoch(r.receivedAt) + 1 && epoch(r.receivedAt) <= windows[0].endedAt + 1)
        && replayLateHomeTail(e, settings.maxCleanupMs);
      // Keep the cell-local replay bounded: the second pass reopens the same sealed cell.
      if (lateHome?.network) proof.lateHomes.add(key);
      if (app === "corten" && cell.outcome === "unsupported" && windows.length === 1 && replayCanceledHomeClose(e, context, windows[0]))
        proof.closedCancellations.add(key);
      const network = lateHome?.network ?? reconcileNativeNetwork(e);
      const workers = lateHome?.workers ?? replayWorkerAbsence(j), peer = lateHome?.peer ?? replayPeerApplicability(j, workers, network);
      proof.lifetimes.set(key, { workers, peer });
      if (workers.status !== "verified" || peer.status !== "verified") block("native-worker-or-peer-proof-missing");
      if (network.outcome !== "reconciled") { proof.responses = false; block("native-semantic-network-proof-missing"); }
      for (const [r, phase, role] of readbackEntries(e)) {
        if (!r?.responseEvidence) { proof.readbacks = false; block("independent-readback-response-missing"); continue; }
        need(!readIds.has(r.requestId), "Reused independent native read identity"); readIds.add(r.requestId);
        need(text(r.observer) && !domObservers.has(r.observer), "Reused native read/DOM observer"); domObservers.add(r.observer);
        const c = n.contexts.find((c) => c.id === r.context);
        need(context && c && c.role === role && c.app === app && c.case === cell.case && c.source === context.source, "Independent readback/context identity differs");
        same([r.app, r.case, r.source, r.round, r.phase, r.path], [app, cell.case, nativeCaseSources.get(cell.case), summary.options.round, phase, targets[app]?.readback?.path], "Independent readback source/phase/endpoint differs");
        need(c.createdAt <= r.startedAt && r.startedAt <= r.finishedAt && r.finishedAt <= c.closeStartedAt, "Independent read outside native context window");
        const response = replayResponse(reader, r.responseEvidence, { requestId: r.requestId, responseSha256: r.responseSha256, path: r.path, status: r.status });
        same(response.value, r.alerts, "Independent public readback differs from retained bytes");
        contextIds.add(c.id);
      }
      for (const row of e.steps) {
        for (const [dom, parser] of [[row.dom, false], ...(row.document ? [[row.document, true]] : [])]) {
          const c = parser ? n.contexts.find((c) => c.id === dom.context) : context;
          if (parser) {
            need(c?.role === "ssr-parser" && c.app === app && c.case === cell.case && c.id !== context?.id, "Independent parser context differs");
            need(!contextIds.has(c.id), "Reused independent parser context"); contextIds.add(c.id);
          }
          const response = replayDOMObservation(reader, dom, row, e, c, cell.case, domObservers, parser, lateHome?.network);
          if (!response) {
            replayUnboundDOM(reader, dom, row, cell.case);
            proof.responses = false; block("public-dom-native-binding-missing"); continue;
          }
          if (!response.extractionComplete) { proof.responses = false; block("public-dom-extraction-incomplete"); }
        }
      }
    }
    if (n.contexts.some((c) => !contextIds.has(c.id))) block("unbound-native-context");
    result.cleanupComplete = contextsComplete && execution.cleanupComplete && !summary.cleanupFailures.length;
    if (!summary.complete || summary.failures.length) block("producer-incomplete");
    if (!result.cleanupComplete) block("apparatus-cleanup-incomplete");
    proof.allowObservedCleanupFailure = !result.blocked.length;
    const replayed = replaySaved(input, proof); result.inventory = replayed.inventory;
    need(replayed.outcome !== "invalid", replayed.invalid.join("; "));
    for (const reason of replayed.blocked) if (!["Native matrix contains unqualified or missing proof", "Native image build failed"].includes(reason)) block(`capture:${reason}`);
    result.cells = nativeAttemptCells(replayed.cells, summary);
    const selected = result.cells.filter((c) => c.selected);
    result.selectedComplete = !result.blocked.length && selected.length > 0 && selected.every((c) => c.attemptComplete);
    result.attemptComplete = result.selectedComplete && result.cells.length === candidates.length * summary.effectivePlan.cases.length && result.cells.every((c) => c.attemptComplete);
    const manifest = reader.finish(); same(manifest, n.manifest, "Native store changed during replay");
    files.unchanged();
    const outer = [...files.entries].filter(([, f]) => !f.directory).map(([path]) => ({ path, sha256: files.hash(path) }));
    files.unchanged();
    if (!execution.blocked.length && sourcesComplete && result.cleanupComplete && execution.participants.every((p) => p.imageId && p.terminal)) result.hostSubject = {
      schema: removalModes ? "native-browser-host-subject/v3" : "native-browser-host-subject/v2",
      executionWindow: execution.executionWindow, processWindows: execution.processWindows,
      toolIdentities, participants: execution.participants,
      subjectSha256: execution.subjectSha256, filesSha256: sha256(encoded(outer)) };
    if (!result.selectedComplete) block("selected-proof-incomplete");
    if (!result.attemptComplete) block("matrix-incomplete");
    result.qualificationPassed = result.attemptComplete && !result.blocked.length && summary.qualificationPassed === true;
    result.status = result.blocked.length ? "blocked" : result.qualificationPassed ? "verified" : "failed";
    result.intrinsic = { valid: true, complete: result.attemptComplete && !result.blocked.length, passed: result.qualificationPassed, cleanupPassed: result.cleanupComplete };
    result.expectedExitCode = expectedNativeExitCode(result.qualificationPassed);
  } catch (error) { result.invalid.push(String(error.message).split("\n")[0]); }
  return result;
}

function replaySaved(input = {}, nativeProof = null) {
  const result = { schema: "native-browser-saved-validation/v1", outcome: "invalid", qualificationPassed: false, readyForLoad: false, invalid: [], blocked: [], inventory: null, cells: [] };
  const block = (reason) => { if (!result.blocked.includes(reason)) result.blocked.push(reason); };
  try {
    exactKeys(input, ["folder", "round", "commit"], "Exactly folder, round and commit are required");
    const { folder, round, commit } = input;
    need(text(round) && /^w[1-9]\d*$/.test(round) && text(commit) && commitId.test(commit), "Explicit round wN and full lowercase producer commit ID required");
    const files = nativeProof?.files ?? savedFiles(folder);
    // The native cell reader is bound to the cell objects in the canonical summary it validated.
    const summary = nativeProof ? nativeProof.summary : files.json("summary.json");
    const records = files.json("marketplace.json", false);
    need(summary.schema === schema || nativeProof && summary.schema === recordSchema, "Unknown raw summary schema"); same(summary.group, "fullstack-browser", "Wrong benchmark group");
    const readCell = nativeProof?.readCell ?? ((cell) => cell);
    same(records, fixtureRecords(), "Saved numeric fixture differs from current canonical fixture");
    same(summary.fixtureSha256, sha256(JSON.stringify(records)), "Fixture hash mismatch");
    const plan = createBrowserPlan({ records }); same(summary.effectivePlan, plan, "Plan/profile inventory differs from current contract"); same(summary.settings, settings, "Saved options/settings differ from current native settings");
    const options = summary.options;
    need(object(options), "Missing run options");
    exactKeys(options, ["round", "targets", "out", "apps", "cases", "build", ...(nativeProof && options.isolated === true ? ["isolated"] : [])], "Unknown/missing run option");
    const args = [round, "--out", localPath(options.out), "--apps", list(options.apps) ? options.apps.join(",") : ""];
    if (options.build === true) args.push("--build"); else need(options.build === false, "Malformed build option");
    if (options.isolated === true) args.push("--isolated");
    if (options.targets !== null) args.push("--targets", localPath(options.targets));
    if (options.cases !== null) { need(list(options.cases), "Malformed selected profiles"); args.push("--cases", options.cases.join(",")); }
    same(parseOptions(args), options, "Run options do not round-trip through current parser"); same(options.round, round, "Round mismatch");
    need(options.cases === null || options.cases.every((key) => plan.cases.some((p) => p.key === key)), "Unknown selected profile");
    need(hash.test(summary.targetsSha256), "Missing/malformed target manifest hash");
    if (options.targets === null) same(summary.targetsSha256, sha256(JSON.stringify(Object.fromEntries(candidates.map((a) => [a, { image: `cb-marketplace-${a}`, readback: { path: "/api/alerts" } }])))), "Default target manifest hash mismatch");
    else if (!nativeProof?.targets) block("Custom target manifest not bundled; recorded external path is never opened");
    need(text(summary.task) && /^browser-[a-f0-9-]+$/.test(summary.task) && finite(Date.parse(summary.startedAt)) && finite(Date.parse(summary.finishedAt)) && Date.parse(summary.finishedAt) >= Date.parse(summary.startedAt), "Malformed run identity/timestamps");
    need(typeof summary.complete === "boolean" && list(summary.failures) && list(summary.cleanupFailures), "Malformed completion/failure summary");
    need(object(summary.host) && ["hostname", "platform", "release", "node"].every((k) => text(summary.host[k])) && list(summary.limits), "Malformed host/limits provenance");
    const code = summary.code;
    need(object(code) && code.commit === commit && typeof code.dirty === "boolean" && typeof code.status === "string" && code.dirty === Boolean(code.status) && hash.test(code.runnerDiffSha256), "Invalid source commit/dirty provenance");
    if (code.dirty) block("Dirty producer checkout cannot establish clean source correspondence");
    else same(code.runnerDiffSha256, sha256(""), "Clean producer has nonempty runner diff hash");
    const currentFiles = readdirSync(here).filter((p) => p.endsWith(".mjs")).sort();
    need(object(code.runnerFiles) && Object.keys(code.runnerFiles).length > 0, "Missing runner source hashes");
    for (const [name, value] of Object.entries(code.runnerFiles)) need(currentFiles.includes(name) && hash.test(value), "Unknown runner file or malformed source hash");
    if (!isDeepStrictEqual(Object.keys(code.runnerFiles).sort(), currentFiles)
      || currentFiles.some((name) => code.runnerFiles[name] !== sha256(readFileSync(join(here, name))))) block("Producer runner hashes differ from current validator sources; historical evidence is not upgraded");
    if (!nativeProof?.sources) block("Commit/source-tree authenticity is not independently bundled; no Git, replacements, grafts or remote lookup is consulted");
    same(summary.retainedFamilies, retainedFamilies.map((f) => ({ ...f, outcome: "not-run", reason: "Retained; not replaced by native browser diagnostics" })), "Retained benchmark family inventory differs");
    exactKeys(summary.cells, candidates, "Missing/extra native candidate");
    need(object(summary.images) && object(summary.builds) && Object.keys(summary.images).every((a) => candidates.includes(a)) && Object.keys(summary.builds).every((a) => candidates.includes(a)), "Unknown native image/build candidate");
    const expectedFiles = ["summary.json", "marketplace.json", "captures/manifest.json", ...candidates.map((a) => `captures/${a}.json`), ...Object.keys(summary.builds).map((a) => `build-${a}.log`),
      ...(nativeProof ? ["native-evidence/manifest.json", ...nativeProof.manifest.files.map((f) => f.path)] : [])];
    same([...files.entries].filter(([, e]) => !e.directory).map(([p]) => p).sort(), expectedFiles.sort(), "Missing/extra saved native evidence files");
    same([...files.entries].filter(([, e]) => e.directory).map(([p]) => p).sort(), nativeProof ? ["", "captures", "native-evidence", "native-evidence/blobs"] : ["", "captures"], "Unknown saved evidence directory");
    for (const [app, image] of Object.entries(summary.images)) {
      need(/^sha256:[a-f0-9]{64}$/.test(image.id) && list(image.repoDigests) && image.repoDigests.every((d) => /^[a-zA-Z0-9._/:\-]+@sha256:[a-f0-9]{64}$/.test(d))
        && finite(Date.parse(image.created)) && text(image.architecture) && image.os === "linux"
        && (image.builtCommit === null || commitId.test(image.builtCommit)) && [null, "true", "false"].includes(image.builtDirty)
        && typeof image.imageSourceVerified === "boolean", "Malformed immutable native image provenance");
      same(image.imageSourceVerified, image.builtCommit === commit && image.builtDirty === "false", "Image clean-source flag contradicts labels");
      need(hash.test(image.sourceTreeSha256), "Malformed native image source tree hash");
      const failedPrerequisites = nativeProof && options.apps.includes(app) && summary.cells[app]
        .filter((cell) => !options.cases || options.cases.includes(cell.case)).every((cell) => nativeProof.prerequisites.has(`${app}/${cell.case}`));
      if ((!image.imageSourceVerified || code.dirty) && !failedPrerequisites) block("Clean exact-image source correspondence unavailable");
    }
    if (summary.bindingArtifacts !== undefined) {
      need(object(summary.bindingArtifacts) && Object.keys(summary.bindingArtifacts).every((app) => app === "nextjs"), "Unknown emitted binding artifact candidate");
      for (const [app, artifact] of Object.entries(summary.bindingArtifacts)) {
        validateBindingArtifact(artifact);
        same(artifact.imageId, summary.images[app]?.id, "Binding artifact/image identity differs");
        same(artifact.sourceCommit, commit, "Binding artifact/source identity differs");
      }
    }
    for (const [app, build] of Object.entries(summary.builds)) {
      need(options.build && options.apps.includes(app) && build.image === `${summary.task}-${app}` && build.commit === commit && build.dirty === code.dirty && typeof build.passed === "boolean" && hash.test(build.sourceSnapshot), "Malformed native build provenance");
      localPath(build.context); localPath(build.dockerfile);
      const path = app === "corten" ? "bench/marketplace/corten/Dockerfile" : `bench/fullstack/apps/${app}/${app === "sveltekit" ? "Dockerfile.marketplace" : "Dockerfile"}`;
      const normalized = build.dockerfile.replaceAll("\\", "/"); need(normalized.endsWith("/" + path), "Native Dockerfile path mismatch");
      const root = normalized.slice(0, -path.length - 1), context = build.context.replaceAll("\\", "/");
      same(context, app === "corten" ? root : `${root}/bench/fullstack/apps/${app}`, "Native build context path mismatch");
      if (!code.dirty) same(build.sourceSnapshot, cleanSnapshot, "Clean build source snapshot mismatch");
      if (!build.passed) block("Native image build failed");
    }
    const browser = summary.browser;
    if (browser === null) block("Native browser provenance unavailable");
    else { need(browser?.engine === "chromium" && text(browser.version) && text(browser.playwright) && hash.test(browser.executableSha256), "Malformed browser provenance/hash"); localPath(browser.executable); same(browser.launch, { headless: true }, "Native browser launch options mismatch"); }
    const endpoints = new Map();
    for (const app of candidates) {
      const cells = summary.cells[app]; need(Array.isArray(cells), "Missing raw native profiles"); same(cells.map((c) => c?.case), plan.cases.map((p) => p.key), "Missing/extra/duplicate/out-of-order native profiles");
      for (const profile of plan.cases) {
        const cell = readCell(cells.find((c) => c.case === profile.key), app);
        if (cell.outcome !== "not-run") need(options.apps.includes(app) && (!options.cases || options.cases.includes(profile.key)), "Native evidence outside selected run options");
        const reasons = [], derived = replayCell(cell, profile, app, summary, records, (r) => { if (!reasons.includes(r)) reasons.push(r); }, endpoints, nativeProof);
        if (reasons.length) block("Native matrix contains unqualified or missing proof");
        result.cells.push({ app, case: profile.key, outcome: cell.outcome, derived, blocked: reasons });
      }
    }
    const exported = exportBrowserCaptures(summary, records, readCell);
    for (const app of candidates) same(files.json(`captures/${app}.json`), exported.captures[app], `Strict capture differs from current raw projection: ${app}`);
    same(files.json("captures/manifest.json"), exported.manifest, "Strict manifest/hash/provenance differs from raw projection");
    const functional = Object.values(exported.manifest.reports).every((r) => r.validation.functionalPassed);
    same(summary.strictCaptureExport, { manifest: "captures/manifest.json", functionalPassed: functional, readyForLoad: false }, "Strict export summary differs from current validation");
    const group = summary.complete && !code.dirty && !summary.failures.length && !summary.cleanupFailures.length && browser?.engine === "chromium" && candidates.every((app) => {
      const image = summary.images[app], report = exported.manifest.reports[app];
      return image?.imageSourceVerified === true && image.builtCommit === commit && image.builtDirty === "false" && !report.diagnostics.length && report.validation.functionalPassed
        && summary.cells[app].every((saved) => {
          const c = readCell(saved, app);
          return c.outcome === "captured" && c.qualificationPassed && c.evidence?.functionalChecksPassed && c.evidence.domChecksPassed && !c.evidence.failures.length && !c.evidence.gaps.length
            && cleanupObserved(c.evidence) && c.evidence.cleanup?.contextClosed === true && c.evidence.provenance?.stillSameProcess === true;
        });
    });
    same(summary.qualificationPassed, Boolean(group), "Group qualification summary differs from current complete-matrix derivation");
    same(summary.readyForLoad, false, "Saved native diagnostics cannot claim load readiness");
    if (!summary.complete || summary.failures.length || summary.cleanupFailures.length) block("Run incomplete or retains run/cleanup failures");
    result.inventory = { candidates: candidates.length, profiles: plan.cases.length, cells: result.cells.length, captureFiles: candidates.length };
    if (!nativeProof?.execution) block("Producer lacks independently retained container-isolation/configuration and process-inspection receipts");
    if (!nativeProof?.lifetimes) block("Producer lacks an approved native closed-peer/complete worker proof contract; flags do not supply observations");
    if (!nativeProof?.tools || !nativeProof?.responses) block("Browser executable and response bodies are hashed but not bundled for independent byte rehashing; external recorded paths are never opened");
    files.unchanged(); result.outcome = "blocked";
  } catch (error) { result.invalid.push(String(error.message).split("\n")[0]); }
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const args = process.argv.slice(2), options = {};
  try {
    need(args.length === 6, "Usage: node bench/fullstack-browser/verify.mjs --folder directory --round wN --commit full-sha");
    for (let i = 0; i < args.length; i += 2) { const key = args[i].slice(2); need(args[i].startsWith("--") && ["folder", "round", "commit"].includes(key) && !Object.hasOwn(options, key), "Unknown/duplicate validator option"); options[key] = args[i + 1]; }
    const report = await validateSaved(options); console.log(JSON.stringify(report, null, 2));
    process.exitCode = report.schema === "native-browser-saved-validation/v2" ? report.expectedExitCode : report.outcome === "invalid" ? 2 : 1;
  } catch (error) { console.error(error.message); process.exitCode = 2; }
}
