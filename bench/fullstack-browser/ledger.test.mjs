// Apparatus evidence only, not a contender or manufactured positive oracle capture.
import test from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { performance } from "node:perf_hooks";
import { mkdir, writeFile } from "node:fs/promises";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { chromium } from "@playwright/test";
import { reconcileNativeNetwork, reconcileRequests } from "./ledger.mjs";
import { createUpstream, UpstreamAudit, reconcileUpstream, upstreamDelta } from "./upstream.mjs";
import { observeNetwork } from "./observe.mjs";
import { installResourceObserver, ResourceAudit } from "./resources.mjs";
import { mutationProbes } from "./probes.mjs";
import { runJourney } from "./journey.mjs";
import { settings } from "./contract.mjs";
import { replayDocumentNavigation } from "./document-navigation.mjs";
import { replacementHome } from "./navigation.mjs";
import { EvidenceStore, openEvidence } from "./native-evidence.mjs";
import { referenceHtml } from "../marketplace/reference.mjs";
import { records } from "../marketplace/fixtures.mjs";
import { createBrowserPlan } from "../workloads/browser.mjs";

const request = (id) => ({ id, method: "GET", path: "/actual", status: 200, completed: true, failure: null, input: null });
const evidence = () => ({ steps: [{ action: { id: "arrival" }, requests: [request("arrival")] }],
  nativeCleanup: { requests: [request("away")], probe: { requests: [] } }, requestLedger: [request("arrival"), request("away")], networkFailures: [], runtimeErrors: [] });
test("all final IDs and outcomes reconcile once, with no abort or capture-error waiver", () => {
  assert.equal(reconcileRequests(evidence()).outcome, "reconciled");
  for (const change of [
    (e) => e.requestLedger.push(request("late-success")),
    (e) => e.requestLedger.push({ ...request("late-post"), method: "POST", completed: false, failure: "net::ERR_ABORTED", captureError: "missing body" }),
    (e) => { e.requestLedger[0].status = 201; },
    (e) => { e.requestLedger[0].bodySha256 = "late-body"; },
    (e) => { e.requestLedger[0].captureError = "body unavailable"; },
    (e) => { e.requestLedger[0].failure = "blocked"; e.requestLedger[0].intentionallyDisabledPreload = true; },
    (e) => e.requestLedger.pop(),
    (e) => e.requestLedger.push(request("arrival")),
    (e) => e.steps[0].requests.push(request("away")),
    (e) => { delete e.requestLedger; },
    (e) => { delete e.nativeCleanup.requests; },
    (e) => e.networkFailures.push("late observer failure"),
    (e) => e.runtimeErrors.push("late browser error"),
  ]) {
    const e = evidence(); change(e);
    assert.equal(reconcileRequests(e).outcome, "unknown", JSON.stringify(e));
  }
});

async function listen(server) { server.listen(0, "127.0.0.1"); await once(server, "listening"); return `http://127.0.0.1:${server.address().port}`; }
async function close(server) { server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }

async function finishAfterObservation(audit, observationMs, wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms)), now = () => performance.now()) {
  const deadline = audit.ledger.phases.at(-1).after.finishedAt + observationMs;
  // Timer delays can round down; the reconciler requires actual elapsed time.
  while (now() < deadline) await wait(deadline - now());
  await audit.finish();
}

test("observation loop handles early and elapsed deadlines (synthetic unit clock only)", async (t) => {
  // Pure loop controls: no real audit, upstream receipts or native clock claims.
  for (const { name, start, advances, delays, finish } of [
    { name: "retries early wakes until the deadline", start: 100, advances: [0, 24, 1], delays: [25, 25, 1], finish: 125 },
    { name: "does not wait at the deadline", start: 125, advances: [], delays: [], finish: 125 },
    { name: "does not wait after a scheduling pause", start: 142, advances: [], delays: [], finish: 142 },
  ]) await t.test(name, async () => {
    let clock = start;
    const waits = [], finishes = [];
    const audit = { ledger: { phases: [{ after: { finishedAt: 100 } }] }, finish: async () => { finishes.push(clock); } };
    await finishAfterObservation(audit, 25, async (ms) => {
      assert.ok(waits.length < advances.length, "Unexpected wait after the deadline");
      waits.push(ms); clock += advances[waits.length - 1];
    }, () => clock);
    assert.deepEqual(waits, delays);
    assert.deepEqual(finishes, [finish]);
  });
});

test("upstream fixture waits for its measured deadline across timer wakes and scheduling pauses", async () => {
  const upstream = createUpstream({}), base = await listen(upstream);
  try {
    const audit = new UpstreamAudit(async () => (await fetch(base + "/__browser/counters")).json());
    await audit.start();
    for (const phase of ["initial-store", "mutation-probes", "cleanup"]) await audit.end(await audit.begin(phase));
    const observationMs = 25, options = { source: "fixture", actions: [], observationMs };
    const deadline = audit.ledger.phases.at(-1).after.finishedAt + observationMs;
    let wakes = 0, intermediateLedger;
    await finishAfterObservation(audit, observationMs, async (ms) => {
      if (wakes++ === 0) {
        // This actual sample may be early or late if the host pauses before it.
        await audit.finish(); intermediateLedger = structuredClone(audit.ledger);
        return;
      }
      await new Promise((resolve) => setTimeout(resolve, ms));
    });
    assert.ok(audit.ledger.terminal.startedAt >= deadline, "Timer completion alone did not cover the measured interval");
    assert.equal(reconcileUpstream(audit.ledger, options).outcome, "reconciled");
    // An already-elapsed deadline legitimately skips the wait callback entirely.
    if (intermediateLedger) {
      const elapsed = intermediateLedger.terminal.startedAt - intermediateLedger.phases.at(-1).after.finishedAt;
      const intermediate = reconcileUpstream(intermediateLedger, options);
      assert.equal(intermediate.outcome, elapsed < observationMs ? "unknown" : "reconciled");
      assert.deepEqual(intermediate.reasons, elapsed < observationMs ? ["Upstream terminal observation interval incomplete"] : []);
    }
    for (const mutate of [
      (l) => { l.terminal = null; },
      (l) => { l.terminal.error = "counter endpoint unavailable"; },
      (l) => { l.phases.pop(); },
    ]) {
      const altered = structuredClone(audit.ledger); mutate(altered);
      assert.equal(reconcileUpstream(altered, options).outcome, "unknown");
    }
  } finally { await close(upstream); }
});

test("unavailable upstream counters retain errors, not invented zero outcomes", async () => {
  const audit = new UpstreamAudit(async () => { throw new Error("counter endpoint unavailable"); });
  await audit.start();
  for (const phase of ["initial-store", "mutation-probes", "cleanup"]) await assert.rejects(audit.end(await audit.begin(phase)), /counters/);
  await audit.finish();
  assert.equal(audit.ledger.terminal.snapshot, null); assert.equal(audit.ledger.terminal.error, "counter endpoint unavailable");
  assert.equal(reconcileUpstream(audit.ledger, { source: "fixture", actions: [] }).outcome, "unknown");
  assert.throws(() => upstreamDelta({ events: [] }, { events: [] }), /counters/);
});

test("browser cleanup and mutation probes retain real final request and upstream receipts", { timeout: 30000 }, async () => {
  const upstream = createUpstream({ item_1: { id: "item_1", numeric: 125 } });
  const source = await listen(upstream);
  const app = createServer(async (req, res) => {
    if (req.url === "/api/alerts") { res.setHeader("content-type", "application/json"); res.end("[]"); return; }
    if (req.url === "/late-failure") { req.socket.destroy(); return; }
    await (await fetch(source + "/marketplace/records/item_1")).arrayBuffer();
    if (req.method === "POST") { res.writeHead(req.url.endsWith("item_missing") ? 404 : 403); res.end("Rejected"); return; }
    if (req.url === "/cleanup") { await new Promise((resolve) => setTimeout(resolve, 250)); res.end("Away"); return; }
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><header><a href="/">Away</a></header><article class="marketplace"><div class="marketplace__alert"><form method="post" action="/marketplace/en-US/item_1"><input name="email"><input name="target_price"><button>Submit</button></form></div></article><script>
      const root = document.querySelector('article');
      document.querySelector('header a').addEventListener('click', async event => {
        event.preventDefault();
        await (await fetch('/cleanup')).text();
        root.remove();
      }, { once: true });
    </script>`);
  });
  let browser;
  try {
    const base = await listen(app), audit = new UpstreamAudit(async () => (await fetch(source + "/__browser/counters")).json());
    await audit.start();
    browser = await chromium.launch({ headless: true }); const context = await browser.newContext({ serviceWorkers: "block" });
    try {
      await context.addInitScript(installResourceObserver);
      const page = await context.newPage(), cdp = await context.newCDPSession(page), network = observeNetwork(page);
      const resources = new ResourceAudit(page, cdp, true);
      const initial = await audit.begin("initial-store"); await context.request.get(base + "/api/alerts"); await audit.end(initial);
      const arrival = await audit.begin("arrival"); await page.goto(base); await network.drain(); await audit.end(arrival);
      const rows = structuredClone(network.rows);
      const probePhase = await audit.begin("mutation-probes");
      const probes = await mutationProbes({ browser, context, page, base, readback: { path: "/api/alerts" },
        profile: { key: "apparatus", steps: [{ kind: "accepted-write", input: { target_price: "1.25" } }, { itemId: "item_1" }] } });
      assert.deepEqual(probes.failures, []); assert.equal((await audit.end(probePhase)).completed, 3);
      const cleanupPhase = await audit.begin("cleanup");
      const cleanup = await resources.cleanup({ timeoutMs: 5000, observationMs: 25, network, runtimeErrors: [] });
      if (cleanup.outcome !== "observed") {
        const folder = new URL("./work/diagnostics/", import.meta.url);
        await mkdir(folder, { recursive: true });
        await writeFile(new URL(`ledger-cleanup-${Date.now()}-${process.pid}.json`, folder), JSON.stringify(cleanup, null, 2));
      }
      assert.equal(cleanup.outcome, "observed", JSON.stringify(cleanup.failures));
      assert.equal((await audit.end(cleanupPhase)).completed, 1);
      assert.ok(cleanup.requests.some((r) => r.path === "/cleanup" && r.completed));
      await finishAfterObservation(audit, 25);
      const options = { source: "api", actions: ["arrival"], observationMs: 25 };
      const proof = reconcileUpstream(audit.ledger, options);
      assert.equal(proof.outcome, "reconciled", JSON.stringify(proof.reasons)); assert.equal(proof.final.completed, 5);
      const raw = { steps: [{ action: { id: "arrival" }, requests: rows }], nativeCleanup: cleanup, requestLedger: structuredClone(network.rows), networkFailures: [], runtimeErrors: [] };
      assert.equal(reconcileRequests(raw).outcome, "reconciled", JSON.stringify(reconcileRequests(raw).reasons));

      // Mutate actual server snapshots, not synthetic zero/closure evidence.
      for (const mutate of [
        (l) => { l.terminal = null; },
        (l) => { l.phases.splice(2, 1); },
        (l) => { l.terminal.snapshot.events.pop(); },
        (l) => { l.terminal.snapshot.ledger = "restarted"; },
        (l) => { l.terminal.snapshot.events[0].completed++; },
        (l) => { l.terminal.snapshot.events[0].cancelled = l.terminal.snapshot.events[0].started; },
        (l) => { delete l.terminal.snapshot.events[0].completed; },
        (l) => { l.phases[2].before.snapshot = structuredClone(l.phases[2].after.snapshot); },
        (l) => { l.phases[3].before.snapshot = structuredClone(l.phases[3].after.snapshot); },
        (l) => { l.phases[2].after.snapshot.events.at(-1).completed = null; },
        (l) => { l.phases[3].after.snapshot.events.at(-1).completed = null; },
      ]) {
        // Saved JSON has independent occurrences. structuredClone preserves the
        // collector's immutable aliases and would mutate several snapshots.
        const altered = JSON.parse(JSON.stringify(audit.ledger)); mutate(altered);
        assert.equal(reconcileUpstream(altered, options).outcome, "unknown");
      }
      assert.equal(reconcileUpstream(audit.ledger, { ...options, source: "fixture" }).outcome, "unknown");
      await context.request.get(base + "/cleanup"); await audit.finish();
      assert.match(reconcileUpstream(audit.ledger, options).reasons.join(" "), /Late unassigned upstream/);
      await page.evaluate(() => fetch("/late-failure", { method: "POST" }).catch(() => {})); await network.drain();
      raw.requestLedger = structuredClone(network.rows);
      assert.equal(reconcileRequests(raw).outcome, "unknown");
      assert.ok(raw.requestLedger.some((r) => r.method === "POST" && r.failure));

      // The deliberately incomplete page fails semantics; even that journey must
      // retain actual terminal ledgers and keep harness closure separate.
      const failed = await runJourney({ browser, app: "django", base, records: {}, readback: { path: "/api/alerts" }, counters: audit.counters,
        profile: { key: "apparatus", device: "desktop", js: true, source: "api", locale: "en-US",
          steps: [{ id: "arrival", kind: "initial", path: "/", itemId: "item_1", query: {} }] } });
      assert.equal(failed.outcome, "failed"); assert.equal(failed.qualificationPassed, false);
      const e = failed.evidence;
      assert.ok(e.failures.length); assert.ok(e.upstreamLedger.terminal.snapshot.events.length);
      assert.deepEqual(e.upstreamLedger.phases.map((p) => p.phase), ["initial-store", "arrival", "mutation-probes", "cleanup"]);
      assert.equal(e.upstreamReconciliation.outcome, "reconciled", JSON.stringify(e.upstreamReconciliation.reasons));
      assert.equal(e.requestReconciliation.outcome, "reconciled", JSON.stringify(e.requestReconciliation.reasons));
      assert.ok(e.requestLedger.some((r) => r.path === "/cleanup" && r.completed));
      assert.equal(e.cleanup.contextClosed, true); assert.ok(Array.isArray(e.harnessClosedRequestLedger));
    } finally { await context.close(); }
  } finally { if (browser) await browser.close(); await close(app); await close(upstream); }
});

test("native document proof replays the producer's real no-JS receipts and rejects post-navigation work", { timeout: 60000 }, async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-document-proof-"));
  t.after(() => { assert.equal(dirname(resolve(folder)), resolve(tmpdir())); rmSync(folder, { recursive: true, force: true }); });
  const upstream = createUpstream({}), source = await listen(upstream);
  const fixture = records(), whole = createBrowserPlan({ records: fixture }).cases.find((p) => p.key === "fixture-en-US-desktop-no-js");
  const profile = { ...whole, steps: whole.steps.slice(0, 2) };
  const assets = '<link rel="stylesheet" href="/site.css"><link rel="modulepreload" href="/blocked.mjs">';
  let unexpected = false, rejectStylesheet = false;
  const app = createServer((req, res) => {
    if (req.url === "/api/alerts") { res.setHeader("content-type", "application/json"); res.end("[]"); return; }
    if (req.url === "/site.css") { res.setHeader("content-type", "text/css"); res.end("body{color:black}"); return; }
    if (req.url === "/landing.css") {
      if (rejectStylesheet) res.statusCode = 503;
      res.setHeader("content-type", "text/css");
      setTimeout(() => res.end("body{color:black}"), 850);
      return;
    }
    if (req.url === "/blocked.mjs") { res.setHeader("content-type", "text/javascript"); res.end("throw new Error('must not run')"); return; }
    res.setHeader("content-type", "text/html");
    const record = fixture[req.url.split("/").at(-1)];
    if (record) {
      res.end(referenceHtml(record, "en-US").replace(/<base [^>]+>/, assets).replace("<body>", `<body><header><a href="${replacementHome}">Away</a></header>`));
    } else {
      const redirect = unexpected && req.url === replacementHome ? '<meta http-equiv="refresh" content="0;url=/unexpected">' : "";
      res.end(`<!doctype html><head>${redirect}${assets.replace("/site.css", "/landing.css")}</head><body>Native landing</body>`);
    }
  });
  let browser;
  try {
    const base = await listen(app);
    browser = await chromium.launch({ headless: true, args: ["--enable-automation", "--disable-back-forward-cache"] });
    const observe = () => runJourney({ browser, app: "react-router", base, profile, records: fixture, readback: { path: "/api/alerts" },
      counters: async () => (await fetch(source + "/__browser/counters")).json() });
    const cell = await observe(), e = cell.evidence;
    assert.equal(e.nativeCleanup.requests.find((r) => r.path === "/landing.css")?.completed, true,
      "Record the completed slow landing stylesheet, not its in-flight state at document commit");
    assert.equal(cell.qualificationPassed, false, "apparatus has no marketplace semantic parity");
    assert.equal(e.documentNavigationProof?.outcome, "proved", e.documentNavigationProof?.reason ?? e.failures.join("; "));
    assert.equal(e.steps[1].retired.owned, null);
    assert.equal(e.nativeCleanup.retired.owned, null); assert.equal(e.nativeCleanup.probe, null);
    assert.equal(e.requestReconciliation.outcome, "reconciled");
    assert.equal(reconcileNativeNetwork(e, false).outcome, "unknown", "strict stack requirement still applies outside the variant");
    assert.deepEqual(Object.keys(Object.groupBy(e.documentNavigationProof.requests, (r) => r.classification)).sort(),
      ["document", "intentionally-disabled-preload", "parser-asset"]);
    assert.equal(e.documentNavigationProof.requests.length, e.requestLedger.length);
    assert.ok(e.requestLedger.some((r) => r.path === "/blocked.mjs" && r.failure === "csp" && r.status === null && !r.completed));
    const store = new EvidenceStore(folder), ref = store.recordJSON("cell", e); store.seal();
    const reader = openEvidence(folder), raw = reader.json(ref); reader.finish();
    assert.deepEqual(replayDocumentNavigation(raw, profile, settings), e.documentNavigationProof);

    for (const [name, alter] of [
      ["missing unique-context terminal probe", (r) => { r.platformLifecycle.events = r.platformLifecycle.events.filter((v) => v.event !== "unique-context-read-probe"); }],
      ["forged replacement scope", (r) => { r.steps[1].resources.scope = r.steps[0].resources.scope; }],
      ["invented dead realm counts", (r) => { r.nativeCleanup.retired.owned = r.nativeCleanup.before.scopes[0].owned; }],
      ["missing landing settlement", (r) => { delete r.nativeCleanup.landingSettledAt; }],
      ["landing settled before its request completion", (r) => {
        const c = r.nativeCleanup, events = r.platformLifecycle.events;
        const dispatch = events.find((v) => v.event === "Network.requestWillBeSent" && v.path === "/landing.css");
        c.landingSettledAt = Math.max(dispatch.receivedAt, c.after.at);
      }],
      ["missing final checkpoint", (r) => { delete r.nativeCleanup.terminalResources; }],
      ["post-navigation live resource", (r) => { r.nativeCleanup.terminalResources.scopes[0].owned.pendingTasks = 1; }],
      ["missing native target inventory", (r) => { r.platformLifecycle.events = r.platformLifecycle.events.filter((v) => v.event !== "Target.getTargets" || v.phase !== "terminal"); }],
      ["open long-lived peer", (r) => {
        const j = r.platformLifecycle, index = j.events.findIndex((v) => v.event === "Network.requestWillBeSent");
        j.events.splice(index, 0, { event: "Network.webSocketCreated", receivedAt: j.events[index].receivedAt, request: "unclosed" });
      }],
      ["transient worker with no network proof", (r) => {
        const j = r.platformLifecycle, index = j.events.findIndex((v) => v.event === "Network.requestWillBeSent"), at = j.events[index].receivedAt;
        j.events.splice(index, 0, { event: "Target.targetCreated", receivedAt: at, target: "worker", type: "worker", context: j.target.context },
          { event: "Target.targetDestroyed", receivedAt: at, target: "worker" });
      }],
      ["missing HTTP stack receipt", (r) => {
        const id = r.platformLifecycle.events.find((v) => v.event === "Network.requestWillBeSent" && v.type === "Stylesheet").request;
        r.platformLifecycle.events = r.platformLifecycle.events.filter((v) => v.event !== "Network.requestWillBeSentExtraInfo" || v.request !== id);
      }],
      ["unmatched preload", (r) => { r.platformLifecycle.documents[0].preloads = []; }],
      ["preload laundered into successful work", (r) => { const row = r.requestLedger.find((q) => q.failure); row.failure = null; row.completed = true; row.status = 200; }],
      ["missing assigned failed request", (r) => { const rows = r.steps[0].requests; rows.splice(rows.findIndex((q) => q.failure), 1); }],
      ["parser asset labelled application router transport", (r) => { r.steps[0].requests.find((q) => q.resource === "stylesheet").transport = "router"; }],
      ["upstream terminal missing", (r) => { r.upstreamLedger.terminal = null; }],
      ["upstream work still pending at cleanup", (r) => {
        const event = { request: "late", id: "item_1", status: 200, started: 1, completed: null, cancelled: null };
        r.upstreamLedger.phases.at(-1).after.snapshot.events.push(event);
      }],
    ]) await t.test(name, () => {
      const changed = structuredClone(raw); alter(changed);
      assert.equal(replayDocumentNavigation(changed, profile, settings).outcome, "unknown");
    });
    rejectStylesheet = true;
    const badStylesheet = (await observe()).evidence;
    assert.ok(badStylesheet.requestLedger.some((r) => r.path === "/landing.css" && r.status === 503));
    assert.notEqual(badStylesheet.documentNavigationProof?.outcome, "proved");
    rejectStylesheet = false;
    unexpected = true;
    const late = (await observe()).evidence;
    assert.ok(late.requestLedger.some((r) => r.path === "/unexpected" && r.resource === "document"), "real post-navigation request reached Chromium");
    assert.notEqual(late.documentNavigationProof?.outcome, "proved");
  } finally { if (browser) await browser.close(); await close(app); await close(upstream); }
});
