// Synthetic unavailable diagnostics and loopback browser receipts, never whole-run qualification.
import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:http";
import { performance } from "node:perf_hooks";
import { randomUUID } from "node:crypto";
import { chromium } from "@playwright/test";
import { copyFileSync, existsSync, linkSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmdirSync, rmSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { nativeAttemptCells, replayCell, validateSaved } from "./verify.mjs";
import { cellReader, cellRecordName, recordSchema, retainCell } from "./cell-records.mjs";
import { encoded, EvidenceStore, openEvidence } from "./native-evidence.mjs";
import { collectBrowserDOM } from "./native-browser-dom.mjs";
import { retainBrowserDOMProjection } from "./native-responses.mjs";
import { replayPeerApplicability, replayWorkerAbsence } from "./native-lifetimes.mjs";
import { candidates, emptyCells, retainedFamilies, schema, settings, sha256 } from "./contract.mjs";
import { records as fixtureRecords } from "../marketplace/fixtures.mjs";
import { labels } from "../marketplace/records.mjs";
import { referenceHtml } from "../marketplace/reference.mjs";
import { createBrowserPlan } from "../workloads/browser.mjs";
import { exportBrowserCaptures, projectCase, oracleSettings } from "./capture.mjs";
import { createUpstream, UpstreamAudit, reconcileUpstream } from "./upstream.mjs";
import { reconcileNativeNetwork, reconcileRequests } from "./ledger.mjs";
import { lateHomeFailure, replayCanceledHomeClose, replayLateHomeTail } from "./late-home.mjs";
import { classifyNoJSRequests, validatePlatformRetirement } from "./lifecycle.mjs";
import { PlatformLifecycle } from "./lifecycle.mjs";
import { installResourceObserver, ResourceAudit } from "./resources.mjs";
import { beginBindingWindow, finishBindingWindow, nuxtActionWriteEndpoint } from "./binding-window.mjs";
import { runJourney } from "./journey.mjs";
import { oldHomeCancellation, replayCortenActionResources, replayDocumentNavigation, replayJSReplacement, usesReplacementDocumentResources } from "./document-navigation.mjs";
import { nuxtSubmitMissing } from "./navigation.mjs";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "../.."), script = join(repo, "bench/fullstack-browser/verify.mjs");
const commit = "a".repeat(40), records = fixtureRecords(), plan = createBrowserPlan({ records });
const pretty = (file, value) => writeFileSync(file, JSON.stringify(value, null, 2) + "\n");
const runnerFiles = Object.fromEntries(readdirSync(dirname(script)).filter((p) => p.endsWith(".mjs")).sort()
  .map((p) => [p, sha256(readFileSync(join(dirname(script), p)))]));

function unavailable() {
  return { schema, group: "fullstack-browser", startedAt: "2026-01-01T00:00:00.000Z", finishedAt: "2026-01-01T00:00:01.000Z", task: "browser-abcdef12",
    effectivePlan: structuredClone(plan), settings: structuredClone(settings), code: { commit, dirty: false, status: "", runnerFiles: structuredClone(runnerFiles), runnerDiffSha256: sha256("") },
    fixtureSha256: sha256(JSON.stringify(records)), targetsSha256: sha256("unbundled apparatus targets"),
    host: { hostname: "synthetic-unavailable", platform: process.platform, release: "apparatus", node: process.version },
    options: { round: "w1", targets: "targets.json", out: "bench/fullstack-browser/work/verify-apparatus", apps: ["nuxt"], cases: null, build: false },
    images: {}, builds: {}, browser: null, cells: emptyCells(plan), complete: false, qualificationPassed: false, readyForLoad: false,
    retainedFamilies: retainedFamilies.map((f) => ({ ...f, outcome: "not-run", reason: "Retained; not replaced by native browser diagnostics" })),
    limits: ["Synthetic unavailable apparatus, not native contender execution"], cleanupFailures: [], failures: ["No native execution attempted"] };
}

function fixture(t, summary = unavailable()) {
  const folder = mkdtempSync(join(tmpdir(), "browser-verify-"));
  const expectedRound = summary.options.round, expectedCommit = summary.code.commit;
  // Only this freshly created absolute directory is removed, never a saved run.
  t.after(() => { assert.equal(dirname(resolve(folder)), resolve(tmpdir())); rmSync(folder, { recursive: true, force: true }); });
  mkdirSync(join(folder, "captures")); writeFileSync(join(folder, "marketplace.json"), JSON.stringify(records));
  const save = (reproject = true) => {
    if (reproject) {
      const exported = exportBrowserCaptures(summary, records);
      for (const app of candidates) pretty(join(folder, `captures/${app}.json`), exported.captures[app]);
      pretty(join(folder, "captures/manifest.json"), exported.manifest);
      summary.strictCaptureExport = { manifest: "captures/manifest.json", functionalPassed: Object.values(exported.manifest.reports).every((r) => r.validation.functionalPassed), readyForLoad: false };
    }
    pretty(join(folder, "summary.json"), summary);
  };
  save(); return { folder, summary, save, check: () => validateSaved({ folder, round: expectedRound, commit: expectedCommit }) };
}
function treeHashes(folder) {
  const values = [];
  for (const name of readdirSync(folder).sort()) {
    const path = join(folder, name), stat = lstatSync(path);
    values.push([path, stat.isDirectory() ? treeHashes(path) : sha256(readFileSync(path))]);
  }
  return values;
}

test("native v2 malformed namespace is awaitable invalid evidence, never an observed target failure", async (t) => {
  const f = fixture(t); mkdirSync(join(f.folder, "native-evidence"));
  const before = treeHashes(f.folder), result = await f.check();
  assert.equal(result.schema, "native-browser-saved-validation/v2");
  assert.equal(result.status, "invalid"); assert.ok(result.invalid.length);
  assert.equal(result.attemptComplete, false); assert.equal(result.selectedComplete, false);
  assert.equal(result.qualificationPassed, false); assert.equal(result.cleanupComplete, false); assert.equal(result.hostSubject, null);
  assert.equal(result.expectedExitCode, 1); assert.deepEqual(treeHashes(f.folder), before);
  const cli = spawnSync(process.execPath, [script, "--folder", f.folder, "--round", "w1", "--commit", commit], { encoding: "utf8", timeout: 30000, windowsHide: true });
  assert.equal(cli.status, 1); assert.equal(cli.signal, null);
  const saved = JSON.parse(cli.stdout); assert.equal(saved.schema, result.schema); assert.equal(saved.status, "invalid"); assert.equal(saved.expectedExitCode, 1);
  assert.deepEqual(treeHashes(f.folder), before);
});

async function sealedDOMFixture(t, { contradictArticleCount = false } = {}) {
  const { captureSources } = await import("../workloads/isolated/contract.mjs");
  const { captureSource, captureTools } = await import("./native-source.mjs");
  const { captureLiveInputs } = await import("./run.mjs");
  const { ExecutionLedger } = await import("./native-execution.mjs");
  // Use the exact committed checkout and locked tool bytes; no native participant was launched.
  const measured = execFileSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).trim();
  const source = captureSources(measured), summary = unavailable();
  summary.code.commit = measured;
  const f = fixture(t, summary), app = "nuxt";
  const cases = plan.cases.filter((p) => p.device === "desktop" && p.source === "api" && p.locale === "en-US");
  assert.equal(cases.length, 2);
  assert.deepEqual(cases.map((p) => p.js).sort(), [false, true]);
  summary.options.cases = cases.map((p) => p.key);
  const store = new EvidenceStore(f.folder), cells = summary.cells[app];
  const targets = { [app]: { image: `cb-marketplace-${app}`, readback: { path: "/api/alerts" } } };
  const inputs = captureLiveInputs(store, source), executable = chromium.executablePath();
  const tools = captureTools(store, { browserExecutable: executable });
  const ledger = new ExecutionLedger(store, { task: summary.task, commit: measured, startedAt: Date.parse(summary.startedAt) });
  summary.targetsSha256 = sha256(JSON.stringify(targets));
  summary.browser = { engine: "chromium", version: "not-launched", playwright: tools.packages.find((p) => p.name === "playwright").version,
    executable, executableSha256: tools.browser.sha256, launch: { headless: true } };
  summary.native = { schema: "native-browser-run/v2", source: store.record("source", captureSource(store, measured)),
    sourceBinding: store.record("source-binding", source), inputsBefore: store.record("inputs-before", inputs), inputsAfter: store.record("inputs-after", inputs),
    toolsBefore: store.record("tools-before", tools), toolsAfter: store.record("tools-after", tools),
    execution: ledger.finish({ endedAt: Date.parse(summary.finishedAt) }), targets: store.record("targets", targets),
    contexts: [], browserTerminal: null, manifest: null };
  const browser = await chromium.launch({ headless: true });
  try {
    for (const profile of cases) {
      const action = profile.steps[0], nativeURL = `http://127.0.0.1${action.path}`;
      const body = referenceHtml(records[action.itemId], profile.locale), { e } = failedRaw(summary, profile, app);
      const context = await browser.newContext({ javaScriptEnabled: profile.js, serviceWorkers: "block" });
      try {
        await context.route("**/*", (route) => route.request().url() === nativeURL && route.request().isNavigationRequest()
          ? route.fulfill({ contentType: "text/html", body }) : route.abort());
        const page = await context.newPage();
        await page.goto(nativeURL);
        await page.evaluate(installResourceObserver);
        const identity = { context: randomUUID(), case: profile.key, action: action.id,
          scope: await page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint().scope),
          originatingResponse: { requestId: randomUUID(), sha256: sha256(body) } };
        const observation = await collectBrowserDOM(page, identity);
        assert.equal(observation.failure, null);
        assert.equal(observation.result.articleCount, 1);
        const expected = { observer: observation.observer, ...identity, readInterval: observation.readInterval, url: observation.url };
        const size = store.files.size, responseEvidence = retainBrowserDOMProjection(store, observation, expected);
        assert.ok(store.files.size > size + 1, "a raw root read must leave real typed child pages unread");
        e.steps.push({ action, at: 0, requests: [], failures: ["No native linkage"], lifecycleFailures: [], errors: [],
          domPassed: false, document: null, dom: { ...expected, responseEvidence, page: observation.result.page, error: null,
            articleCount: contradictArticleCount && !profile.js ? 2 : 1, extractionComplete: true, native: { markers: {} } } });
      } finally { await context.close(); }
    }
  } finally { await browser.close(); }
  f.save(); // The strict projection sees the same observations before they are sealed.

  const indices = cases.map((profile) => cells.findIndex((c) => c.case === profile.key));
  const originalCell = cells[indices[0]];
  for (const index of indices) cells[index] = retainCell(store, app, index, cells[index]);
  assert.notEqual(cells[indices[0]].evidence.sha256, cells[indices[1]].evidence.sha256);
  summary.native.manifest = store.seal();
  summary.schema = recordSchema;
  f.save(false);
  return { f, summary, app, cases, indices, cells, originalCell };
}

test("production saved reader refuses a row that contradicts its unbound DOM transcript", { timeout: 240000 }, async (t) => {
  const { f } = await sealedDOMFixture(t, { contradictArticleCount: true });
  const result = await f.check();
  assert.equal(result.status, "invalid");
  assert.deepEqual(result.invalid, ["Native DOM model differs from typed public transcript"]);
  assert.equal(result.intrinsic.valid, false);
  assert.equal(result.qualificationPassed, false);
});

test("production saved replay closes sealed cell roots and unbound DOM transcripts", { timeout: 480000 }, async (t) => {
  const { f, summary, app, cases, indices, cells, originalCell } = await sealedDOMFixture(t);

  const summaryPath = join(f.folder, "summary.json"), before = readFileSync(summaryPath);
  const intact = await f.check();
  assert.equal(intact.schema, "native-browser-saved-validation/v2");
  assert.deepEqual(intact.invalid, []);
  assert.equal(intact.intrinsic.valid, true, "strict inventory closure must follow the second pass");
  assert.equal(intact.status, "blocked", "missing native evidence still prevents qualification");
  assert.ok(intact.blocked.includes("public-dom-native-binding-missing"));
  assert.equal(intact.qualificationPassed, false);
  assert.equal(intact.cells.length, candidates.length * plan.cases.length);
  assert.deepEqual(intact.cells.filter((c) => c.selected).map((c) => [c.app, c.case, c.outcome]), cases.map((c) => [app, c.key, "failed"]));
  assert.ok(readFileSync(summaryPath).equals(before));

  const [first, second] = indices.map((index) => cells[index]);
  [first.evidence, second.evidence] = [second.evidence, first.evidence];
  f.save(false);
  const swappedBytes = readFileSync(summaryPath), swapped = await f.check();
  assert.equal(swapped.status, "invalid");
  assert.deepEqual(swapped.invalid, ["Cell evidence root binding differs"]);
  assert.ok(readFileSync(summaryPath).equals(swappedBytes));
  [first.evidence, second.evidence] = [second.evidence, first.evidence];

  const manifest = summary.native.manifest, manifestPath = join(f.folder, "native-evidence", "manifest.json");
  // Re-seal the exact test namespace with each hostile addition. Each retained
  // blob is named by its real bytes and the producer and on-disk manifests agree.
  const extraFixture = (t, add) => {
    const scratch = mkdtempSync(join(tmpdir(), "browser-verify-dom-"));
    t.after(() => rmSync(scratch, { recursive: true }));
    const additions = new EvidenceStore(scratch), ref = add(additions), delta = additions.seal();
    const known = new Set(manifest.files.map((file) => file.sha256));
    const added = delta.files.filter((file) => !known.has(file.sha256));
    for (const { path } of added) writeFileSync(join(f.folder, path), readFileSync(join(scratch, path)), { flag: "wx" });
    const files = [...manifest.files, ...added].sort((a, b) => a.path.localeCompare(b.path, "en"));
    summary.native.manifest = { ...manifest, records: { ...manifest.records, ...delta.records },
      structured: [...new Set([...manifest.structured, ...delta.structured])].sort(), files, sha256: sha256(encoded(files)) };
    writeFileSync(manifestPath, encoded(summary.native.manifest));
    if (ref) first.evidence = ref;
    f.save(false);
    t.after(() => {
      for (const { path } of added) unlinkSync(join(f.folder, path));
      summary.native.manifest = manifest; first.evidence = manifest.records[cellRecordName(app, indices[0])];
      writeFileSync(manifestPath, encoded(manifest));
    });
  };
  for (const [name, mutation, refusal] of [
    ["wrong receipt kind", (receipt) => { receipt.type = "public-dom-read-projection"; }, "Native DOM requires installed browser projection"],
    ["malformed structured child", (receipt, store) => {
      const child = store.blob(encoded(["unknown-page-kind", []]));
      receipt.body = store.blob(encoded(["o", [["events", child]]]));
      for (const ref of [child, receipt.body]) store.structured.add(ref.sha256);
    }, "Unknown JSON record node"],
  ]) await t.test(name, async (t) => {
    extraFixture(t, (store) => {
      const evidence = structuredClone(originalCell.evidence);
      mutation(evidence.steps[0].dom.responseEvidence, store);
      return store.record(cellRecordName(app, indices[0]), evidence);
    });
    const result = await f.check();
    assert.equal(result.status, "invalid");
    assert.deepEqual(result.invalid, [refusal]);
  });
  await t.test("unrelated otherwise valid page still refuses", async (t) => {
    extraFixture(t, (store) => { store.json({ note: "unrelated valid raw structured page" }); });
    const result = await f.check();
    assert.equal(result.status, "invalid");
    assert.deepEqual(result.invalid, ["unconsumed evidence blob"]);
  });

  before[before.length - 1] = 0x20; // Semantically equivalent JSON, but not the producer encoding.
  writeFileSync(summaryPath, before);
  const noncanonical = await f.check();
  assert.equal(noncanonical.status, "invalid");
  assert.deepEqual(noncanonical.invalid, ["Noncanonical/malformed saved JSON summary.json"]);
});

async function documentFixture(profile, check, {
  app = "corten", busyLanding = false, lateLanding = false, lateDetached = false, afterCutoff = false, closeRequest = false,
  owner, observation, runtimeLanding = null, runtimeActions = false, leptosFault = null,
} = {}) {
  const upstream = createUpstream({}), sessions = new Map(), locale = labels[profile.locale];
  const cleanupHref = usesReplacementDocumentResources(app) ? "/?marketplace-cleanup=1" : "/";
  const exactDocument = profile.js && cleanupHref !== "/";
  const runtime = runtimeLanding && readFileSync(join(repo, "crates/corten/js/dist/corten.js"));
  const runtimeTags = '<meta name="corten-scripts" content="/assets/"><meta name="corten-shell" content="fixture"><script type="module" src="/runtime.js"></script>';
  const styles = '<link rel="stylesheet" href="/fixture.css">';
  const assets = styles
    + (app === "nuxt" ? '<script type="application/json" id="__NUXT_DATA__">[]</script>'
      : app === "corten" ? '<script type="application/json">{"corten":{}}</script>'
      : app === "react-router" ? '<script>window.__reactRouter = {};</script>'
      : app === "tanstack-start" ? '<script>window.__TSR = {};</script>' : "")
    + (profile.js ? `<script defer src="/${leptosFault ? "fixture-leptos" : "fixture"}.js"></script>` : '<link rel="modulepreload" href="/disabled.mjs">');
  let base, landingServed = false, lateSent = false, tailSent = false, tailPageErrors = 0;
  let finishCrossing, crossingArrived;
  const crossingRequest = new Promise((resolve) => { crossingArrived = resolve; });
  // Loopback conformance apparatus, not a contender or an authenticated image.
  const server = createServer(async (req, res) => {
    const url = new URL(req.url, base), itemId = url.pathname.split("/").at(-1), record = records[itemId];
    const send = (status, type, body) => { res.writeHead(status, { "content-type": type }); res.end(body); };
    if (url.pathname === "/") landingServed = true;
    if (runtime && url.pathname === "/runtime.js") return send(200, "text/javascript",
      runtimeLanding === "wrong-body" ? Buffer.concat([runtime, Buffer.from("\n// different body\n")]) : runtime);
    if (runtimeLanding === "abort" && url.pathname === "/" && req.headers["sec-fetch-dest"] === "empty") {
      res.writeHead(200, { "content-type": "text/html" });
      res.write("<!doctype html>");
      return;
    }
    if (url.pathname === "/late-cleanup") {
      if (afterCutoff === "crossing") {
        res.writeHead(200, { "content-type": "text/plain" });
        res.write("Late work");
        finishCrossing = () => res.end(" finished");
        crossingArrived();
        return;
      }
      return send(200, "text/plain", "Late work finished");
    }
    if (url.pathname === "/tail-cleanup") return send(200, "text/plain", "Tail work finished");
    if (url.pathname === "/close-cleanup") return send(200, "text/plain", "Closing work finished");
    if (url.pathname === "/probe-post" && ["GET", "POST"].includes(req.method)) return send(200, "text/plain", "Cleanup work finished");
    if (url.pathname === "/fixture.css") return send(200, "text/css", "body{color:black}");
    if (busyLanding && url.pathname === "/busy-landing.js") return send(200, "text/javascript", "setInterval(() => {}, 1000);");
    if (url.pathname === "/fixture.js" || leptosFault && url.pathname === "/fixture-leptos.js") return send(200, "text/javascript", `
      if (${exactDocument}) {
        window.__hydratedAt = performance.now();
        window.addEventListener('fixture-window', () => {});
        document.addEventListener('fixture-document', () => {});
        if (${app === "react-router"}) document.querySelector('header')?.addEventListener('fixture-shell', () => {});
      }
      if (${profile.fixtureMeasuredFinalCleanup === true}) {
        window.leaveWithListener = async () => {
          const method = ${JSON.stringify(profile.fixtureLandingMethod ?? null)};
          if (method) await (await fetch("/probe-post", { method })).text();
          const article = document.querySelector("article.marketplace");
          article.querySelector("input").addEventListener("invalid", () => {
            if (${profile.fixtureProbePost === true}) Promise.resolve().then(() =>
              setTimeout(() => fetch("/probe-post", { method: "POST" }), 40));
          });
          article.remove();
          window.detachedForCleanup = true;
        };
        document.querySelector("header a")?.setAttribute("onclick", "window.leaveWithListener();return false");
      }
      window.filter = async (form) => {
        const url = new URL(form.action), params = new URLSearchParams(new FormData(form));
        url.search = params;
        const html = await (await fetch(url)).text();
        const article = new DOMParser().parseFromString(html, "text/html").querySelector("article");
        document.querySelector("article").replaceWith(article);
      };
    `);
    if (url.pathname === "/disabled.mjs") return send(200, "text/javascript", "throw new Error('must not run')");
    const cookie = /(?:^|; )session=([^;]+)/.exec(req.headers.cookie ?? "")?.[1];
    let session = sessions.get(cookie);
    if (url.pathname === "/api/alerts") return send(200, "application/json", JSON.stringify(session?.alerts ?? []));
    if (!record) {
      const pageRuntime = runtime && (url.pathname === "/" || runtimeActions) ? runtimeTags : "";
      const home = url.pathname === "/";
      const markedHome = home && cleanupHref !== "/" && url.pathname + url.search === cleanupHref;
      const busyScript = markedHome && busyLanding ? '<script defer src="/busy-landing.js"></script>' : "";
      return send(home ? 200 : 404, "text/html", `<!doctype html><head>${markedHome ? styles : assets}${pageRuntime}${busyScript}</head><body><h1>${home ? "Landing" : "Not found"}</h1></body>`);
    }
    if (!session) {
      const id = randomUUID();
      sessions.set(id, session = { alerts: [], flash: "" });
      res.setHeader("set-cookie", `session=${id}; HttpOnly; SameSite=Lax; Path=/`);
    }
    let message = session.flash, status = 200;
    session.flash = "";
    if (req.method === "POST") {
      if (req.headers.origin !== base || req.headers["sec-fetch-site"] === "cross-site") return send(403, "text/plain", "Rejected");
      let body = "";
      for await (const part of req) body += part;
      const fields = new URLSearchParams(body), email = fields.get("email");
      if (!email?.includes("@")) { status = 422; message = locale.invalid_email; }
      else if (fields.get("target_price") !== "1.25") { status = 422; message = locale.invalid_price; }
      else {
        session.alerts.push({ item_id: itemId, email, target_minor: 125 });
        const values = { email, title: record.title, price: "$1.25" };
        session.flash = locale.alert_set.replace(/\{(email|title|price)\}/g, (_, key) => values[key]);
        res.writeHead(303, { location: url.pathname }); res.end(); return;
      }
    }
    const query = url.searchParams;
    let html = referenceHtml(record, profile.locale, { seller: query.get("seller") ?? "", sort: query.get("sort") ?? "asc",
      all: query.get("offers") === "all", message });
    if (runtimeActions && query.has("seller") && query.get("sort") !== "desc")
      html = html.replace('<article class="marketplace">', '<article class="marketplace" data-filter-result>');
    if (profile.js && !exactDocument && req.method === "GET" && !query.has("seller") && !message)
      html = html.replace('method="get"', 'method="get" onsubmit="window.filter(this);return false"');
    if (leptosFault) html = html.replace('method="post"', 'method="post" data-leptos-alert-action="/api/marketplace-alert"');
    const initial = profile.fixtureDocumentResources && !session.documentResources && req.method === "GET" && url.pathname === profile.steps[0].path && !url.search;
    if (initial) session.documentResources = true;
    const setup = initial ? `<script>
      document.addEventListener('document-control', () => {});
      document.querySelector('header').addEventListener('shell-control', () => {});
      window.controlObserver = new MutationObserver(() => {});
      window.controlObserver.observe(document.documentElement, { childList: true });
      ${profile.fixtureRetiredListener ? "document.querySelector('article input').addEventListener('invalid', () => {});" : ""}
    </script>` : "";
    const aborted = runtimeLanding === "abort" ? `<script>
      document.querySelector('header a').onclick = async (event) => {
        event.preventDefault();
        const stop = new AbortController();
        await fetch("/", { signal: stop.signal });
        stop.abort();
        location.assign("/");
      };
    </script>` : "";
    send(status, "text/html", html.replace(/<base [^>]+>/, assets + (runtimeActions ? runtimeTags : ""))
      .replace("<html ", runtimeActions ? '<html onpointerover="if(event.isTrusted)event.stopPropagation()" ' : "<html ")
      .replace("<body>", `<body${runtimeActions ? " data-reload data-no-prefetch" : ""}><header><a href="${cleanupHref}">Away</a></header>`)
      .replace("</body>", `${setup}${aborted}</body>`));
  });
  const listen = async (server) => { server.listen(0, "127.0.0.1"); await once(server, "listening"); return `http://127.0.0.1:${server.address().port}`; };
  let browser;
  const landedPage = () => {
    const page = browser.contexts().flatMap((c) => c.pages()).find((p) => p.url() === base + cleanupHref);
    assert.ok(page, "Native landing page unavailable in loopback fixture");
    return page;
  };
  try {
    base = await listen(server);
    const source = await listen(upstream);
    browser = await chromium.launch({ headless: true, args: ["--enable-automation"] });
    let faultCount = 0;
    if (leptosFault) {
      const create = browser.newContext.bind(browser);
      owner.mock.method(browser, "newContext", async (...args) => {
        const context = await create(...args), attach = context.newCDPSession.bind(context);
        owner.mock.method(context, "newCDPSession", async (...args) => {
          const session = await attach(...args), send = session.send.bind(session);
          let submit = false;
          owner.mock.method(session, "send", async (method, params) => {
            if (method === "Page.createIsolatedWorld" && params.worldName === "corten-leptos-submit") submit = true;
            if (submit && leptosFault === "finish" && method === "Runtime.callFunctionOn" && params.functionDeclaration.includes(".finish(")) {
              faultCount++; throw new Error("Injected lost Leptos finish command");
            }
            const reply = await send(method, params);
            if (submit && leptosFault === "arm" && method === "Runtime.evaluate") {
              faultCount++; throw new Error("Injected lost Leptos arm reply");
            }
            return reply;
          });
          return session;
        });
        return context;
      });
    }
    const requestDuringClose = (page) => {
      const context = page.context(), close = context.close.bind(context);
      context.close = async (...args) => {
        try { assert.equal(await page.evaluate(async () => (await fetch("/close-cleanup")).text()), "Closing work finished"); }
        finally { await close(...args); }
      };
    };
    if (closeRequest) {
      const { finish } = UpstreamAudit.prototype;
      owner.mock.method(UpstreamAudit.prototype, "finish", function () {
        requestDuringClose(landedPage());
        return finish.call(this);
      });
    }
    if (afterCutoff) {
      const { finish } = UpstreamAudit.prototype;
      const { snapshot } = PlatformLifecycle.prototype;
      let lifecycle;
      owner.mock.method(PlatformLifecycle.prototype, "snapshot", function () {
        const result = snapshot.call(this);
        if (result.boundaries.endedAt !== undefined && result.documents.some((r) => r.path === "/")) lifecycle ??= this;
        return result;
      });
      if (afterCutoff === "crossing") {
        const { finishObservation } = PlatformLifecycle.prototype;
        const { checkpoint } = ResourceAudit.prototype;
        let released = false;
        owner.mock.method(PlatformLifecycle.prototype, "finishObservation", async function (...args) {
          const original = await finishObservation.apply(this, args);
          lifecycle ??= this;
          return original;
        });
        owner.mock.method(ResourceAudit.prototype, "checkpoint", async function (...args) {
          const result = await checkpoint.apply(this, args);
          if (!lifecycle || released) return result;
          released = true;
          finishCrossing();
          const dispatch = lifecycle.events.find((r) => r.event === "Network.requestWillBeSent" && r.path === "/late-cleanup");
          assert.ok(dispatch);
          const arrived = () => lifecycle.events.some((r) => r.event === "Network.loadingFinished" && r.request === dispatch.request);
          const deadline = performance.now() + 3000;
          while (!arrived() && performance.now() < deadline) await new Promise((r) => setTimeout(r, 5));
          assert.ok(arrived(), "The native terminal arrives before the final checkpoint returns");
          return result;
        });
      }
      owner.mock.method(UpstreamAudit.prototype, "finish", async function () {
        assert.ok(lateSent && !tailSent);
        tailSent = true;
        const method = afterCutoff === "POST" ? "POST" : "GET";
        const page = landedPage();
        const [finished, body] = await Promise.all([
          page.waitForEvent("requestfinished", { predicate: (r) => r.url() === base + "/tail-cleanup", timeout: 5000 }),
          page.evaluate(async (method) => (await fetch("/tail-cleanup", { method })).text(), method),
        ]);
        assert.equal(finished.method(), method);
        assert.equal(body, "Tail work finished");
        assert.ok(lifecycle, "The original native snapshot precedes the fixture's final request");
        const sent = () => {
          const d = lifecycle.events.find((r) => r.event === "Network.requestWillBeSent" && r.path === "/tail-cleanup");
          return d && lifecycle.events.some((r) => r.event === "Network.loadingFinished" && r.request === d.request);
        };
        const deadline = performance.now() + 1000;
        while (!sent() && performance.now() < deadline) await new Promise((r) => setTimeout(r, 5));
        assert.ok(sent(), "The native request terminal precedes the fixture's upstream sample");
        if (afterCutoff === "closing") requestDuringClose(page);
        if (afterCutoff === "pageerror") {
          const { captureLateHomeAnchor } = PlatformLifecycle.prototype;
          owner.mock.method(PlatformLifecycle.prototype, "captureLateHomeAnchor", async function (...args) {
            const message = "Uncaught loopback error before late Home anchor";
            const [error] = await Promise.all([
              page.waitForEvent("pageerror", { predicate: (e) => e.message === message, timeout: 5000 }),
              page.evaluate((text) => { queueMicrotask(() => { throw new Error(text); }); }, message),
            ]);
            assert.equal(error.message, message);
            tailPageErrors++;
            return captureLateHomeAnchor.apply(this, args);
          });
        }
        return finish.call(this);
      });
    }
    const { fixtureDocumentResources, fixtureRetiredListener, ...journeyProfile } = profile;
    if (observation) observation.caseStartedAt = Date.now();
    const cell = await runJourney({ browser, app, base, profile: journeyProfile, records, readback: { path: "/api/alerts" },
      observation,
      counters: async () => {
        // The first counters sample after the cleanup link is the post-cleanup sample,
        // after the producer has settled the landing and taken its request slice.
        if (lateLanding && landingServed && !lateSent) {
          lateSent = true;
          const page = landedPage();
          if (afterCutoff === "crossing") {
            assert.equal(await page.evaluate(async () => {
              const response = await fetch("/late-cleanup");
              void response.text();
              return response.status;
            }), 200);
            await crossingRequest;
          } else assert.equal(await page.evaluate(async () => (await fetch("/late-cleanup")).text()), "Late work finished");
        }
        if (lateDetached && !lateSent) {
          for (const page of browser.contexts().flatMap((c) => c.pages())) {
            if (!page.url().startsWith(base + "/marketplace/") || !await page.evaluate(() => window.detachedForCleanup === true)) continue;
            lateSent = true;
            assert.equal(await page.evaluate(async () => (await fetch("/late-cleanup")).text()), "Late work finished");
            break;
          }
        }
        return (await fetch(source + "/__browser/counters")).json();
      } });
    if (observation) observation.caseEndedAt = Date.now();
    if (afterCutoff === "pageerror") assert.equal(tailPageErrors, 1);
    if (leptosFault) { assert.equal(faultCount, 1); assert.equal(browser.contexts().length, 0); }
    await check(cell, app);
  } finally {
    if (browser) {
      if (observation) {
        const terminal = observation.browserTerminal = { closeStartedAt: Date.now(), contextsBefore: browser.contexts().map((c) => observation.byContext.get(c)?.id ?? null),
          disconnectedAt: null, closeCompletedAt: null, connectedAfter: null };
        browser.once("disconnected", () => { terminal.disconnectedAt = Date.now(); });
        await browser.close();
        terminal.closeCompletedAt = Date.now(); terminal.connectedAfter = browser.isConnected();
      } else await browser.close();
    }
    await Promise.all([server, upstream].filter((s) => s.listening).map((s) => {
      s.closeAllConnections(); return new Promise((r) => s.close(r));
    }));
  }
}

test("lost Leptos submit acknowledgements replay as interrupted writes, not contradictory results", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((c) => c.key === "fixture-en-US-desktop-js");
  for (const fault of ["arm", "finish"]) await t.test(fault, async (t) => {
    await documentFixture(profile, (cell, app) => {
      const { evidence } = cell, last = evidence.steps.at(-1);
      assert.equal(cell.outcome, "failed");
      assert.equal(cell.qualificationPassed, false);
      assert.equal(evidence.cleanup.contextClosed, true);
      assert.equal(last.action.kind, "accepted-write");
      assert.equal(last.dom, null);
      assert.equal(last.readback, null);
      const blocked = [];
      replayCell(cell, profile, app, { options: { targets: null }, images: {} }, records, (reason) => blocked.push(reason), new Map());
      assert.ok(blocked.includes("Functional checks interrupted before aggregate observation"));
      assert.deepEqual(last.failures, ["Leptos submit observer teardown unconfirmed"]);
    }, { app: "leptos", owner: t, leptosFault: fault });
  });
});

function savedDocumentFixture(t, cell, app, profile) {
  const summary = unavailable();
  summary.options.apps = [app]; summary.options.cases = [profile.key];
  summary.images[app] = { id: "sha256:" + "b".repeat(64), repoDigests: [], created: summary.startedAt, architecture: "amd64", os: "linux",
    builtCommit: commit, builtDirty: "false", imageSourceVerified: true, sourceTreeSha256: "c".repeat(64) };
  cell.evidence.provenance = { containerId: "d".repeat(64), imageId: summary.images[app].id, startedAt: summary.startedAt, source: profile.source, stillSameProcess: true,
    configuration: { cpus: 1, memoryBytes: 2 ** 30, marketplaceSource: profile.source, fixtureSha256: summary.fixtureSha256 } };
  summary.cells[app][plan.cases.indexOf(profile)] = cell;
  const f = fixture(t, summary);
  const projected = JSON.parse(readFileSync(join(f.folder, "captures", `${app}.json`))).cases.find((c) => c.case === profile.key);
  const report = JSON.parse(readFileSync(join(f.folder, "captures", "manifest.json"))).reports[app];
  return { f, projected, report };
}

test("Nuxt refuses unbound JS writes before dispatch and replays that refusal",
  { timeout: 120000 }, async () => {
    const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
    assert.ok(profile);
    await documentFixture(profile, async (cell, app) => {
      const writes = cell.evidence.steps.filter((row, i) => profile.steps[i].input);
      assert.equal(writes.length, 3);
      for (const row of writes) {
        assert.equal(row.requests.some(({ method }) => method === "POST"), false);
        assert.ok(row.failures.includes(nuxtSubmitMissing), row.failures.join("; "));
      }
      assert.equal(cell.evidence.functionalChecksPassed, false);
      assert.equal(cell.qualificationPassed, false);
      const replay = () => replayCell(cell, profile, app, { options: { targets: null }, images: {} }, records, () => {}, new Map());
      assert.doesNotThrow(replay);
      cell.evidence.functionalChecksPassed = true;
      assert.throws(replay, /Failed independent readback hidden by functional outcome/);
    }, { app: "nuxt" });
  });

test("Nuxt proves the native no-JS document fallback without treating it as a hydrated write",
  { timeout: 60000 }, async (t) => {
    const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-no-js");
    await documentFixture(profile, async (cell, app) => {
      assert.equal(cell.evidence.functionalChecksPassed, true, cell.evidence.failures.join("; "));
      const writes = cell.evidence.steps.filter((row) => row.action.input);
      assert.equal(writes.length, 3);
      for (const row of writes) {
        const posts = row.requests.filter(({ method }) => method === "POST");
        assert.equal(posts.length, 1);
        assert.equal(posts[0].transport, "document");
        assert.equal(posts[0].completed, true);
        assert.equal(row.readback.outcome, "read");
        assert.equal(nuxtActionWriteEndpoint(row, posts[0], cell.evidence, profile.key), null);
        const naked = { ...row, formBefore: { ...row.formBefore, enhancement: { path: row.formBefore.action, transport: "document" } } };
        assert.equal(nuxtActionWriteEndpoint(naked, posts[0], cell.evidence, profile.key), null);
      }
      const { f } = savedDocumentFixture(t, cell, app, profile);
      const checked = await f.check();
      assert.deepEqual(checked.invalid, []);
    }, { app: "nuxt" });
  });

test("complete native no-JS document journey survives strict export and independent saved replay", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-no-js");
  await documentFixture(profile, async (cell, app) => {
    const e = cell.evidence;
    assert.equal(cell.outcome, "captured", [...e.failures, ...e.gaps].join("; "));
    assert.equal(cell.qualificationPassed, true);
    assert.equal(e.documentNavigationProof.outcome, "proved");
    const cleanup = e.nativeCleanup;
    assert.equal(cleanup.outcome, "unsupported", "The obsolete realm cannot supply the DOM probe");
    assert.equal(cleanup.retired.owned, null);
    assert.equal(cleanup.retired.probeAvailable, false);
    assert.equal(cleanup.probe, null);
    assert.equal(e.platformCleanupProof.outcome, "proved");
    assert.equal(e.platformCleanupProof.terminalProbe.outcome, "context-not-found");
    assert.equal(e.lateHomeTail, undefined);
    const { f, projected, report } = savedDocumentFixture(t, cell, app, profile);
    assert.deepEqual(report.diagnostics, []);
    assert.deepEqual(report.validation.cases.find((r) => r.case === profile.key), { case: profile.key, outcome: "captured",
      functionalPassed: true, observedSteps: profile.steps.length });
    const accepted = projected.steps.find((r) => r.action.kind === "accepted-write");
    assert.deepEqual(accepted.requests.filter((r) => r.transport === "document").map((r) => [r.method, r.status]), [["POST", 303], ["GET", 200]]);
    assert.ok(accepted.requests.some((r) => r.path === "/fixture.css" && r.transport === "parser-asset" && r.status === 200));
    assert.ok(accepted.requests.some((r) => r.path === "/disabled.mjs" && r.transport === "intentionally-disabled-preload" && r.failure === "csp"));
    assert.deepEqual(accepted.retired.map((r) => [r.basis, r.owned]), [["platform-destruction", null]]);
    assert.equal(projected.cleanup.kind, "platform-destruction");
    for (const key of ["dom", "detached", "afterProbe", "probe"]) assert.equal(projected.cleanup[key], null, key);
    const before = treeHashes(f.folder), result = await f.check();
    assert.deepEqual(result.invalid, []);
    assert.equal(result.outcome, "blocked", "One loopback cell cannot supply native run/container proof");
    const replayed = result.cells.find((c) => c.app === app && c.case === profile.key);
    assert.equal(replayed.outcome, "captured");
    assert.deepEqual(replayed.derived, { requestOutcome: "reconciled", upstreamOutcome: "reconciled",
      retirement: profile.steps.slice(1).map((step) => ({ action: step.id, outcome: "proved" })), noJS: "classified" });
    assert.deepEqual(treeHashes(f.folder), before);
    for (const [name, remove, reason] of [
      ["old unique-context receipt", (raw) => {
        raw.platformLifecycle.events = raw.platformLifecycle.events.filter((row) =>
          row.event !== "unique-context-read-probe" || row.realm !== cleanup.before.realm);
      }, /Bounded terminal unique-context-not-found receipt absent/],
      ["landing document inventory", (raw) => {
        raw.platformLifecycle.documents = raw.platformLifecycle.documents.filter((row) => row.realm !== cleanup.after.realm);
      }, /lacks.*parser|parser observation not bound/],
    ]) {
      const raw = structuredClone(e);
      remove(raw);
      const proof = replayDocumentNavigation(raw, profile, settings);
      assert.equal(proof.outcome, "unknown", name);
      assert.match(proof.reason, reason, name);
    }
    delete e.nativeCleanup.landingSettledAt;
    f.save(false); // Leave the successful projection; the raw clock receipt no longer supports it.
    const tampered = await f.check();
    assert.equal(tampered.outcome, "invalid");
    assert.match(tampered.invalid.join("; "), /document navigation proof differs/i);
  });
});

test("Corten landing attributes only native registrations of the measured runtime", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js"), app = "corten";
  await documentFixture(profile, async (cell) => {
    const e = cell.evidence, c = e.nativeCleanup;
    assert.equal(e.functionalChecksPassed, true, e.failures.join("; "));
    assert.equal(e.domChecksPassed, true);
    assert.ok(c.landingResources.unattributed.listeners > 0 && c.landingResources.unattributed.subscriptions > 0);
    assert.equal(e.jsDocumentNavigationProof.outcome, "proved", e.jsDocumentNavigationProof.reason);
    assert.equal(c.cortenRuntimeLanding.scriptSha256, sha256(readFileSync(join(repo, "crates/corten/js/dist/corten.js"))));
    assert.equal(cell.qualificationPassed, true, e.gaps.join("; "));
    const { f } = savedDocumentFixture(t, cell, app, profile);
    assert.deepEqual((await f.check()).invalid, []);
    const folder = mkdtempSync(join(tmpdir(), "browser-corten-landing-"));
    t.after(() => { assert.equal(dirname(resolve(folder)), resolve(tmpdir())); rmSync(folder, { recursive: true, force: true }); });
    const store = new EvidenceStore(folder), index = plan.cases.indexOf(profile);
    const summary = { ...f.summary, schema: recordSchema, cells: structuredClone(f.summary.cells) };
    const saved = summary.cells[app][index] = retainCell(store, app, index, cell);
    const manifest = store.seal(), reader = openEvidence(folder);
    const unpacked = cellReader(summary, reader)(saved, app).evidence;
    assert.deepEqual(reader.finish(), manifest);
    assert.deepEqual(unpacked.nativeCleanup.cortenRuntimeLanding, c.cortenRuntimeLanding);
    assert.deepEqual(replayJSReplacement(unpacked, profile, settings), e.jsDocumentNavigationProof);

    for (const [name, mutate, reason] of [
      ["old evidence", (c) => { delete c.cortenRuntimeLanding; }, /retains resources/],
      ...["frame", "loader", "observer", "uniqueId", "scope"].map((key) => [key, (c) => { c.cortenRuntimeLanding[key] += "-different"; }, /live native document binding/]),
      ["stale registration observation", (c) => { c.cortenRuntimeLanding.observedAt = c.landingResources.at - 1; }, /live native document binding/],
      ["wrong executed body", (c) => { c.cortenRuntimeLanding.scriptSha256 = "a".repeat(64); }, /measured runtime body/],
      ["wrong fetched script", (c) => { c.cortenRuntimeLanding.urlSha256 = "b".repeat(64); }, /measured runtime body/],
      ["same count, different site", (c) => { c.cortenRuntimeLanding.registrations[0][5]++; }, /sites changed/],
      ["different live registration", (c) => { c.terminalResources.unattributedDetails[0].documentTarget[0] += 64; }, /registrations changed/],
      ["unknown native target", (c) => { delete c.landingResources.unattributedDetails[0].documentTarget; }, /unknown targets/],
      ["extra registration", (c) => {
        const detail = structuredClone(c.terminalResources.unattributedDetails[0]);
        detail.documentTarget[0] += 64;
        c.terminalResources.unattributedDetails.push(detail);
        c.terminalResources.unattributed[detail.kind]++;
      }, /registrations changed/],
      ["owned Marketplace work", (c) => { c.terminalResources.scopes[0].owned.listeners++; }, /retains resources/],
      ["unattributed pending work", (c) => { c.landingResources.unattributed.pendingTasks++; }, /retains resources/],
    ]) {
      const changed = structuredClone(unpacked);
      mutate(changed.nativeCleanup);
      const proof = replayJSReplacement(changed, profile, settings);
      assert.equal(proof.outcome, "unknown", name);
      assert.match(proof.reason, reason, name);
    }
  }, { app, runtimeLanding: "stock" });
});

test("Corten landing refuses different executing bytes at the same runtime sites", { timeout: 60000 }, async () => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async ({ evidence: e, qualificationPassed }) => {
    assert.equal(e.functionalChecksPassed, true, e.failures.join("; "));
    assert.equal(e.domChecksPassed, true);
    assert.ok(e.nativeCleanup.cortenRuntimeLanding?.registrations.length);
    assert.equal(qualificationPassed, false);
    assert.equal(e.jsDocumentNavigationProof.outcome, "unknown");
    assert.match(e.jsDocumentNavigationProof.reason, /measured runtime body/);
  }, { app: "corten", runtimeLanding: "wrong-body" });
});

test("Corten action replay accounts for exact live history and a released hover timeout, not detached work", () => {
  const path = "/marketplace/en-US/item_1", script = readFileSync(join(repo, "crates/corten/js/dist/corten.js"), "utf8");
  const runtime = sha256(script);
  // The first dispose hook is remember's registration on the live history entry.
  const rememberDispose = script.split("\n")[1]?.indexOf('.addEventListener("dispose",') ?? -1;
  assert.ok(rememberDispose >= 0, "Shipped runtime no longer has the live history registration on line 1");
  const urlSha256 = sha256("http://127.0.0.1/runtime.js");
  const binding = { realm: "realm", context: 1, uniqueId: "native-context", frame: "frame", loader: "loader" };
  const zero = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
  const fixed = Object.entries({ window: [40471, 46067, 46097], navigation: [35105, 38857],
    document: [2162, 2796, 27106, 33137, 33235, 33296, 39022, 39022], "document-element": [13610] })
    .flatMap(([type, columns], target) => columns.map((column) => [type === "document-element" ? "subscriptions" : "listeners", 0, target + 1, type, 1, column]))
    .map(([kind, , ...fields], index) => [kind, index + 1, ...fields]);
  const history = ["listeners", 15, 5, "history-entry", 1, rememberDispose + 1], hover = ["timers", 16, 6, "one-shot-clock", 1, 33192];
  const make = (id, scope, at, dynamic) => {
    const registrations = [...fixed, ...dynamic];
    const snapshot = { realm: binding.realm, observer: id, scope, at, document: { path }, scriptExecutionEnabled: true, unsupported: [],
      scopes: [{ scope, connected: true, owned: { ...zero } }],
      unattributed: { ...zero, subscriptions: 1, listeners: 13 + Number(dynamic.includes(history)), timers: Number(dynamic.includes(hover)) },
      unattributedDetails: registrations.map(([kind, ...target]) => ({ kind, documentTarget: target.slice(0, 3) })) };
    return [snapshot, { ...binding, observer: id, scope, observedAt: at + 2, scriptSha256: runtime, urlSha256, registrations }];
  };
  const row = (id, scope, at, domExtra, settledExtra) => {
    const [resourcesAtDOM, cortenRuntimeAtDOM] = make(`${id}-dom`, scope, at + 2, domExtra);
    const [resources, cortenRuntimeResources] = make(`${id}-settled`, scope, at + 8, settledExtra);
    return { action: { id, path }, dispatchStartedAt: at, dom: { observer: `${id}-document` }, resourcesAtDOM, resources,
      cortenRuntimeAtDOM, cortenRuntimeResources };
  };
  const rows = [row("initial", "realm:1", 10, [], []), row("filter", "realm:2", 30, [history, hover], [history])];
  const after = rows.at(-1).resources;
  rows[1].resourcesAtDOM.scopes.push({ scope: "realm:1", connected: false, owned: { ...zero } });
  after.scopes.push({ scope: "realm:1", connected: false, owned: { ...zero } });
  const journal = { realms: [{ ...binding, observedAt: 11 }], boundaries: { terminalStartedAt: 70 },
    documents: rows.map((r) => ({ ...binding, path, scope: r.resources.scope, observer: r.dom.observer, observedAt: r.resources.at + 1,
      identityObservation: { uniqueId: binding.uniqueId, startedAt: r.resources.at + 2, finishedAt: r.resources.at + 3 } })) };
  const before = { ...structuredClone(after), observer: "before", at: 55 };
  const cleanup = { before, navigation: { at: 60 } };
  const network = [{ dispatch: { type: "Script", ...binding, urlSha256, sameDocumentOrigin: true },
    response: { status: 200 }, body: { bodySha256: runtime, receivedAt: 9 }, terminal: { event: "Network.loadingFinished" } }];
  const read = (x, deadline = 8) => replayCortenActionResources(x.journal, x.cleanup, x.rows, x.network, [], deadline);
  const fixture = { journal, cleanup, rows, network };
  assert.deepEqual(read(fixture), ["initial", "filter"]);
  assert.equal(read(fixture, 7), undefined, "ordered samples arrived after the action deadline");
  for (const [name, alter] of [
    ["HTTP 404 runtime", (x) => { x.network[0].response.status = 404; }],
    ["missing runtime response", (x) => { delete x.network[0].response; }],
    ["prior scope missing at DOM", (x) => { x.rows[1].resourcesAtDOM.scopes.pop(); }],
    ["prior scope missing when settled", (x) => { x.rows[1].resources.scopes.pop(); }],
    ["prior scope missing before cleanup", (x) => { x.cleanup.before.scopes.pop(); }],
    ["duplicate retired scope", (x) => { x.rows[1].resourcesAtDOM.scopes.push(x.rows[1].resourcesAtDOM.scopes[1]); }],
  ]) {
    const copy = structuredClone(fixture); alter(copy); assert.equal(read(copy), undefined, name);
  }
  for (const [name, alter] of [
    ["different script response", (x) => { x.network[0].body.bodySha256 = "a".repeat(64); }],
    ["different context", (x) => { x.rows[1].cortenRuntimeAtDOM.uniqueId = "wrong"; }],
    ["stale receipt", (x) => { x.rows[1].cortenRuntimeResources.observedAt = 33; }],
    ["other clock registration site", (x) => { x.rows[1].cortenRuntimeAtDOM.registrations.at(-1)[5]++; }],
    ["other history registration column", (x) => { x.rows[1].cortenRuntimeResources.registrations.at(-1)[5]++; }],
    ["retained clock", (x) => { const r = x.rows[1]; r.resources.unattributed.timers++; r.resources.unattributedDetails.push(r.resourcesAtDOM.unattributedDetails.at(-1));
      r.cortenRuntimeResources.registrations.push(r.cortenRuntimeAtDOM.registrations.at(-1)); }],
    ["detached work", (x) => { x.rows[1].resources.scopes[1].owned.listeners++; }],
    ["later work", (x) => { x.cleanup.before.unattributed.listeners++; }],
    ["absent receipt", (x) => { delete x.rows[1].cortenRuntimeAtDOM; }],
  ]) {
    const copy = structuredClone(fixture); alter(copy); assert.equal(read(copy), undefined, name);
  }
});

test("Corten journey observes the stock hover clock release before saving the settled action", { timeout: 90000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  const filter = profile.steps.find((r) => r.kind === "filter");
  const { checkpoint } = ResourceAudit.prototype;
  let triggered = false;
  t.mock.method(ResourceAudit.prototype, "checkpoint", async function (...args) {
    if (!triggered && new URL(this.page.url()).pathname === filter.path) {
      // Fire the known clock in the same renderer task as the first checkpoint.
      // The rest of the checkpoint, capture and replay use the production path.
      const page = this.page, evaluate = page.evaluate;
      page.evaluate = async (_, allow) => {
        page.evaluate = evaluate;
        const { sample, fired } = await evaluate.call(page, (allow) => {
          const fired = Boolean(document.querySelector("article[data-filter-result]"));
          if (fired) document.documentElement.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }));
          return { fired, sample: globalThis.__fullstackBrowserAudit?.checkpoint(allow) ?? null };
        }, allow);
        triggered = fired;
        return sample;
      };
      try { return await checkpoint.apply(this, args); }
      finally { page.evaluate = evaluate; }
    }
    return checkpoint.apply(this, args);
  });
  await documentFixture(profile, (cell) => {
    const e = cell.evidence, row = e.steps.find((r) => r.action.id === filter.id);
    assert.equal(triggered, true);
    assert.equal(e.functionalChecksPassed, true, e.failures.join("; "));
    assert.equal(row.resourcesAtDOM.unattributed.timers, 1);
    assert.ok(row.cortenRuntimeAtDOM?.registrations.some((r) => r[3] === "one-shot-clock"));
    assert.equal(row.resources.unattributed.timers, 0);
    const proof = replayJSReplacement(e, profile, settings);
    assert.equal(proof.outcome, "proved", proof.reason);
    assert.deepEqual(proof.cortenDocumentResources, profile.steps.map((r) => r.id));
    assert.equal(cell.qualificationPassed, true);
  }, { app: "corten", runtimeLanding: "stock", runtimeActions: true });
});

test("late Home failure uses exact Corten action resource proof without hiding earlier work", { timeout: 90000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, (cell, app) => {
    const e = cell.evidence, { f } = savedDocumentFixture(t, cell, app, profile);
    const tail = replayLateHomeTail(e, settings.maxCleanupMs);
    assert.ok(tail.network, tail.reason);
    const proof = replayJSReplacement(e, profile, settings, { lateHome: tail });
    assert.equal(proof.outcome, "proved", proof.reason);
    assert.deepEqual(proof.cortenDocumentResources, profile.steps.map((r) => r.id));
    const replay = (raw) => {
      const blocked = [], key = `${app}/${profile.key}`;
      const derived = replayCell(raw, profile, app, f.summary, records, (r) => blocked.push(r), new Map(), {
        readbacks: true, allowObservedCleanupFailure: true, domObservers: new Set(), lateHomes: new Set([key]),
        lifetimes: new Map([[key, { workers: tail.workers, peer: tail.peer }]]),
      });
      return { blocked, derived };
    };
    const good = replay(cell);
    assert.deepEqual(good.blocked, [], good.blocked.join("; "));
    assert.deepEqual(good.derived.semanticFailures, [lateHomeFailure]);
    assert.equal(cell.qualificationPassed, false);
    const detached = structuredClone(cell), before = detached.evidence.nativeCleanup.before;
    before.scopes.push({ scope: `${before.realm}:7777`, connected: false, owned: { ...before.scopes[0].owned, listeners: 1 } });
    detached.evidence.cleanup.nativePageScope = structuredClone(detached.evidence.nativeCleanup);
    assert.ok(replay(detached).blocked.includes("Observed landing failure cannot cover an earlier native resource failure"));
    for (const [corrupt, reason] of [
      [(sample) => sample.unsupported.push("Unknown independent resource"), /unknown ownership/],
      [(sample) => { sample.unattributed.listeners++; }, /unknown ownership|registrations changed/],
      [(sample) => {
        for (const key of Object.keys(sample.unattributed)) sample.unattributed[key] = 0;
        sample.unattributedDetails.push({ kind: "timers", documentTarget: [9001, 9002, "one-shot-clock"] });
      }, /contradictory registration details/],
      [(sample, cleanup) => { sample.observer = cleanup.before.observer; }, /distinct first live resource checkpoint/],
      [(sample, _cleanup, evidence) => { sample.observer = evidence.steps.at(-1).resources.observer; }, /distinct first live resource checkpoint/],
    ]) {
      const changed = structuredClone(cell);
      corrupt(changed.evidence.nativeCleanup.after, changed.evidence.nativeCleanup, changed.evidence);
      changed.evidence.cleanup.nativePageScope = structuredClone(changed.evidence.nativeCleanup);
      assert.match(replayJSReplacement(changed.evidence, profile, settings, { lateHome: tail }).reason, reason);
      const refused = replay(changed);
      assert.deepEqual(refused.derived.semanticFailures, []);
      assert.ok(refused.blocked.length);
    }
  }, { app: "corten", runtimeLanding: "stock", runtimeActions: true, lateLanding: true, afterCutoff: "crossing", owner: t });
});

test("late Home failure does not excuse generic initial document resources", { timeout: 90000 }, async (t) => {
  const profile = { ...plan.cases.find((p) => p.key === "fixture-en-US-desktop-js"), fixtureDocumentResources: true };
  await documentFixture(profile, (cell, app) => {
    const { evidence: e } = cell, { f } = savedDocumentFixture(t, cell, app, profile);
    const tail = replayLateHomeTail(e, settings.maxCleanupMs);
    assert.ok(tail.network, tail.reason);
    const proof = replayJSReplacement(e, profile, settings, { lateHome: tail });
    assert.equal(proof.outcome, "proved", proof.reason);
    assert.deepEqual(proof.initialDocumentResources, [profile.steps[0].id]);
    assert.equal(proof.cortenDocumentResources, undefined);
    const blocked = [], key = `${app}/${profile.key}`;
    replayCell(cell, profile, app, f.summary, records, (r) => blocked.push(r), new Map(), {
      readbacks: true, allowObservedCleanupFailure: true, domObservers: new Set(), lateHomes: new Set([key]),
      lifetimes: new Map([[key, { workers: tail.workers, peer: tail.peer }]]),
    });
    assert.ok(blocked.includes("Observed landing failure cannot cover an earlier native resource failure"));
  }, { lateLanding: true, afterCutoff: "crossing", owner: t });
});

test("an exact aborted old-loader Home Fetch remains a measured Corten failure", { timeout: 90000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell, app) => {
    const { evidence: e, qualificationPassed } = cell;
    const receipt = e.nativeCleanup.cortenRuntimeLanding, network = reconcileNativeNetwork(e, false);
    assert.equal(network.outcome, "reconciled", network.reasons.join("; "));
    assert.ok(receipt?.registrations.length, "The landing still has the measured runtime's registrations");
    const old = network.requests.filter(({ dispatch, terminal }) => dispatch.type === "Fetch" && dispatch.path === "/"
      && terminal.event === "Network.loadingFailed" && terminal.canceled);
    assert.equal(old.length, 1);
    assert.equal(old[0].dispatch.frame, receipt.frame);
    assert.notEqual(old[0].dispatch.loader, receipt.loader);
    assert.equal(old[0].response?.status, 200);
    assert.equal(qualificationPassed, false);
    assert.equal(e.jsDocumentNavigationProof.outcome, "unknown");
    assert.match(e.jsDocumentNavigationProof.reason, /unrelated ownership/);
    const replay = replayJSReplacement(e, profile, settings, { observedLandingCancellation: true });
    assert.equal(replay.outcome, "proved", replay.reason);
    assert.equal(replay.landingCancellation, e.nativeCleanup.requests.find((r) => r.failure === "net::ERR_ABORTED").id);
    assert.equal(replay.cleanup, true);
    const changed = structuredClone(e);
    changed.platformLifecycle.events.find((r) => r.event === "Network.requestWillBeSent" && r.request === old[0].dispatch.request)
      .sameDocumentOrigin = false;
    assert.equal(replayJSReplacement(changed, profile, settings, { observedLandingCancellation: true }).outcome, "unknown");
    const outside = structuredClone(e);
    outside.nativeCleanup.requests = outside.nativeCleanup.requests.filter((r) => r.id !== replay.landingCancellation);
    assert.equal(replayJSReplacement(outside, profile, settings, { observedLandingCancellation: true }).outcome, "unknown");
    const otherURL = structuredClone(e), different = sha256("different-query");
    for (const r of otherURL.platformLifecycle.events)
      if (r.request === old[0].dispatch.request && Object.hasOwn(r, "urlSha256")) r.urlSha256 = different;
    for (const rows of [otherURL.requestLedger, otherURL.nativeCleanup.requests])
      rows.find((r) => r.id === replay.landingCancellation).urlSha256 = different;
    assert.equal(reconcileNativeNetwork(otherURL, false).outcome, "reconciled");
    assert.match(replayJSReplacement(otherURL, profile, settings, { observedLandingCancellation: true }).reason, /one exact retired Corten Home/i);
    const delayed = structuredClone(e);
    const clocks = delayed.platformLifecycle.events.filter((r) => r.event === "native-clock-sample"
      && ["initial-native-clock", "terminal-native-clock"].includes(r.phase));
    const beforeClick = delayed.nativeCleanup.navigation.at / 1000
      + Math.max(...clocks.map((r) => r.at - r.receivedAt / 1000)) - 0.0001;
    delayed.platformLifecycle.events.find((r) => r.event === "Network.requestWillBeSent" && r.request === old[0].dispatch.request).at = beforeClick;
    assert.equal(reconcileNativeNetwork(delayed, false).outcome, "reconciled");
    assert.match(replayJSReplacement(delayed, profile, settings, { observedLandingCancellation: true }).reason, /one exact retired Corten Home/i);
    const lateTime = structuredClone(e);
    const startClock = lateTime.platformLifecycle.events.find((r) => r.event === "native-clock-sample" && r.phase === "initial-native-clock");
    const endClock = lateTime.platformLifecycle.events.find((r) => r.event === "native-clock-sample" && r.phase === "terminal-native-clock");
    const terminal = lateTime.platformLifecycle.events.find((r) => r.event === "Network.loadingFailed"
      && r.request === old[0].dispatch.request);
    // Widen only the initial request's host bracket so the independent
    // network proof still accepts a terminal beyond the common envelope.
    const high = endClock.at - endClock.startedAt / 1000;
    terminal.at = Math.max(terminal.at, terminal.receivedAt / 1000 + high + 0.000001);
    startClock.startedAt = Math.min(startClock.startedAt, (startClock.at - terminal.at) * 1000 + terminal.receivedAt - 1);
    assert.equal(reconcileNativeNetwork(lateTime, false).outcome, "reconciled");
    assert.match(replayJSReplacement(lateTime, profile, settings, { observedLandingCancellation: true }).reason, /one exact retired Corten Home/i);
    const { f } = savedDocumentFixture(t, cell, app, profile);
    const folder = mkdtempSync(join(tmpdir(), "browser-old-home-control-"));
    t.after(() => { assert.equal(dirname(resolve(folder)), resolve(tmpdir())); rmSync(folder, { recursive: true, force: true }); });
    const store = new EvidenceStore(folder);
    const summary = { ...f.summary, schema: recordSchema, cells: structuredClone(f.summary.cells) };
    const saved = summary.cells[app][plan.cases.indexOf(profile)] = retainCell(store, app, plan.cases.indexOf(profile), cell);
    const manifest = store.seal(), reader = openEvidence(folder), unpacked = cellReader(summary, reader)(saved, app);
    assert.deepEqual(reader.finish(), manifest);
    const journal = unpacked.evidence.platformLifecycle, workers = replayWorkerAbsence(journal);
    const peer = replayPeerApplicability(journal, workers, reconcileNativeNetwork(unpacked.evidence, false));
    const proof = { readbacks: true, allowObservedCleanupFailure: true, domObservers: new Set(),
      lifetimes: new Map([[`${app}/${profile.key}`, { workers, peer }]]) };
    const dispose = (raw, native) => {
      const blocked = [], derived = replayCell(raw, profile, app, summary, records, (reason) => blocked.push(reason), new Map(), native);
      const [result] = nativeAttemptCells([{ app, case: profile.key, outcome: raw.outcome, blocked, derived }], summary);
      assert.equal(result.qualificationPassed, false);
      return { result, derived };
    };
    const { result, derived } = dispose(unpacked, proof);
    assert.ok(result.blocked.includes(oldHomeCancellation));
    assert.equal(result.disposition, "proof-missing");
    assert.equal(result.attemptComplete, false);
    assert.deepEqual(derived.semanticFailures, []);
    assert.equal(dispose(unpacked, { ...proof, allowObservedCleanupFailure: false }).result.disposition, "proof-missing");
    const unrelated = structuredClone(unpacked);
    unrelated.evidence.gaps.push("Unrelated resource evidence missing");
    assert.equal(dispose(unrelated, proof).result.disposition, "proof-missing");
    const detached = structuredClone(unpacked), before = detached.evidence.nativeCleanup.before;
    before.scopes.push({ scope: `${before.realm}:7777`, connected: false,
      owned: { ...before.scopes[0].owned, listeners: 1 } });
    detached.evidence.cleanup.nativePageScope = structuredClone(detached.evidence.nativeCleanup);
    assert.equal(dispose(detached, proof).result.disposition, "proof-missing");
    const unsupported = structuredClone(unpacked);
    unsupported.evidence.nativeCleanup.after.unsupported.push("Unknown independent resource");
    unsupported.evidence.cleanup.nativePageScope = structuredClone(unsupported.evidence.nativeCleanup);
    assert.equal(dispose(unsupported, proof).result.disposition, "proof-missing");
  }, { app: "corten", runtimeLanding: "abort" });
});

test("a retired Corten Home cancellation cannot hide a real GET in the closure ledgers", { timeout: 90000 }, async (t) => {
  const app = "corten", profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  const folder = mkdtempSync(join(tmpdir(), "browser-cancellation-closure-"));
  t.after(() => { assert.equal(dirname(resolve(folder)), resolve(tmpdir())); rmSync(folder, { recursive: true, force: true }); });
  const savedFolder = join(folder, "saved");
  mkdirSync(savedFolder);
  const store = new EvidenceStore(savedFolder), index = plan.cases.indexOf(profile);
  const capture = (name) => {
    const observedFolder = join(folder, name);
    mkdirSync(observedFolder);
    return { store: new EvidenceStore(observedFolder), contexts: [], byContext: new Map(), byRequest: new Map(),
      app, case: profile.key, round: "w1", source: profile.source };
  };
  const contextFor = (observation, e) => observation.contexts.find((r) => r.role === "application" && r.id === e.context);
  const windowFor = (observation) => ({ startedAt: observation.caseStartedAt, endedAt: observation.caseEndedAt });
  const cleanObservation = capture("clean");
  await documentFixture(profile, (cell) => {
    const e = cell.evidence, context = contextFor(cleanObservation, e), window = windowFor(cleanObservation);
    assert.ok(context);
    assert.equal(replayCanceledHomeClose(e, context, window), true);
    const events = e.harnessClosedLifecycle.events, target = e.platformLifecycle.target;
    assert.ok(events.slice(e.platformLifecycle.events.length).some((r) => r.event === "Target.targetDestroyed" && r.target === target.target));
    events.push({ event: "Target.targetInfoChanged", receivedAt: events.at(-1).receivedAt, target: target.target, context: target.context, type: "page" });
    assert.equal(replayCanceledHomeClose(e, context, window), false);
  }, { app, runtimeLanding: "abort", owner: t, observation: cleanObservation });
  const observation = capture("extra");
  await documentFixture(profile, (cell) => {
    const e = cell.evidence, j = e.platformLifecycle;
    const original = reconcileNativeNetwork(e, false);
    assert.equal(original.outcome, "reconciled", original.reasons.join("; "));
    assert.equal(replayJSReplacement(e, profile, settings, { observedLandingCancellation: true }).outcome, "proved");
    assert.equal(e.requestLedger.some((r) => r.path === "/close-cleanup"), false);
    const closed = e.harnessClosedRequestLedger.find((r) => r.path === "/close-cleanup");
    assert.deepEqual([closed.method, closed.status, closed.completed], ["GET", 200, true]);
    const suffix = e.harnessClosedLifecycle.events.slice(j.events.length);
    const dispatch = suffix.find((r) => r.event === "Network.requestWillBeSent" && r.urlSha256 === closed.urlSha256);
    assert.ok(dispatch && dispatch.receivedAt > e.requestLedgerEndedAt);
    assert.ok(suffix.some((r) => r.event === "Network.loadingFinished" && r.request === dispatch.request));
    const { f } = savedDocumentFixture(t, cell, app, profile);
    const summary = { ...f.summary, schema: recordSchema, cells: structuredClone(f.summary.cells) };
    const saved = summary.cells[app][index] = retainCell(store, app, index, cell);
    const manifest = store.seal(), reader = openEvidence(savedFolder), raw = cellReader(summary, reader)(saved, app);
    assert.deepEqual(reader.finish(), manifest);
    const context = contextFor(observation, raw.evidence), window = windowFor(observation);
    assert.ok(context);
    const closedCancellations = new Set();
    const key = `${app}/${profile.key}`;
    if (replayCanceledHomeClose(raw.evidence, context, window)) closedCancellations.add(key);
    assert.equal(closedCancellations.size, 0);
    const workers = replayWorkerAbsence(j), peer = replayPeerApplicability(j, workers, original);
    const blocked = [], derived = replayCell(raw, profile, app, summary, records, (reason) => blocked.push(reason), new Map(), {
      readbacks: true, allowObservedCleanupFailure: true, domObservers: new Set(), lifetimes: new Map([[key, { workers, peer }]]), closedCancellations,
    });
    const [result] = nativeAttemptCells([{ app, case: profile.key, outcome: raw.outcome, blocked, derived }], summary);
    assert.equal(result.disposition, "proof-missing");
    assert.equal(result.attemptComplete, false);
    assert.equal(result.qualificationPassed, false);
    assert.ok(blocked.includes(oldHomeCancellation));
    assert.deepEqual(derived.semanticFailures, []);
  }, { app, runtimeLanding: "abort", closeRequest: true, owner: t, observation });
});

test("JS document replacement qualifies independently of same-document retirement", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell, app) => {
    const e = cell.evidence;
    assert.deepEqual(e.failures, []);
    assert.equal(e.functionalChecksPassed, true);
    assert.equal(e.domChecksPassed, true);
    const filter = e.steps.find((r) => r.action.kind === "filter");
    assert.equal(filter.retired.probeAvailable, true, "Actual same-document root retirement remains measured");
    assert.ok(filter.requests.some((r) => r.transport === "fetch"), "JS filter must really run");
    assert.equal(cell.outcome, "captured", e.gaps.join("; "));
    assert.equal(cell.qualificationPassed, true);
    assert.equal(e.documentNavigationProof, undefined, "No-JS path must not run");
    assert.equal(e.lateHomeTail, undefined);
    assert.equal(e.platformCleanupProof.outcome, "proved");
    assert.equal(e.nativeCleanup.retired.owned, null);
    assert.equal(e.nativeCleanup.probe, null);
    const actions = profile.steps.slice(1).filter((s) => s.kind !== "filter").map((s) => s.id);
    assert.deepEqual(e.jsDocumentNavigationProof, { outcome: "proved", reason: null, actions, cleanup: true });
    const { f, projected, report } = savedDocumentFixture(t, cell, app, profile);
    assert.deepEqual(report.diagnostics, []);
    assert.deepEqual(report.validation.cases.find((r) => r.case === profile.key), { case: profile.key, outcome: "captured",
      functionalPassed: true, observedSteps: profile.steps.length });
    assert.equal(projected.cleanup.kind, "platform-destruction");
    for (const key of ["detached", "afterProbe", "probe", "dom"]) assert.equal(projected.cleanup[key], null);
    for (const row of projected.steps.slice(1)) {
      if (row.action.kind === "filter") {
        assert.equal(row.retired[0].basis, undefined);
        assert.ok(row.retired[0].owned && Object.values(row.retired[0].owned).every((n) => n === 0));
        assert.ok(row.requests.some((r) => r.transport === "fetch"));
      } else assert.deepEqual(row.retired.map((r) => [r.basis, r.owned]), [["platform-destruction", null]]);
    }
    assert.ok(projected.cleanup.network.some((r) => r.method === "GET" && r.path === "/fixture.js" && r.status === 200));
    const before = treeHashes(f.folder), result = await f.check();
    assert.deepEqual(result.invalid, []);
    assert.equal(result.outcome, "blocked", "Fixture cannot attest an official matrix/container");
    const replayed = result.cells.find((c) => c.app === app && c.case === profile.key);
    assert.deepEqual(replayed.derived, { requestOutcome: "reconciled", upstreamOutcome: "reconciled",
      retirement: actions.map((action) => ({ action, outcome: "proved" })), noJS: null });
    assert.ok(!replayed.blocked.some((r) => /DOM\/probe cleanup proof unavailable|replacement unproved/.test(r)));
    assert.deepEqual(treeHashes(f.folder), before);
    for (const [name, remove] of [
      ["missing startup cache policy", (r) => { r.platformLifecycle.events = r.platformLifecycle.events.filter((v) => v.event !== "browser-bfcache-policy"); }],
      ["cache not disabled", (r) => { r.platformLifecycle.events.find((v) => v.event === "browser-bfcache-policy").disabled = false; }],
      ["old context terminal probe", (r) => { r.platformLifecycle.events = r.platformLifecycle.events.filter((v) => v.event !== "unique-context-read-probe"); }],
      ["landing parser observation", (r) => { r.platformLifecycle.documents = r.platformLifecycle.documents.filter((v) => v.realm !== r.nativeCleanup.after.realm); }],
      ["landing native network completion", (r) => {
        const rows = r.platformLifecycle.events, loader = r.platformCleanupProof.replacement.commit.loader;
        const document = rows.find((v) => v.event === "Network.requestWillBeSent" && v.type === "Document" && v.loader === loader);
        assert.ok(document);
        r.platformLifecycle.events = rows.filter((v) => v.request !== document.request || v.event !== "Network.loadingFinished");
      }],
      ["landing settlement", (r) => { delete r.nativeCleanup.landingSettledAt; }],
      ["clean terminal landing", (r) => { delete r.nativeCleanup.terminalResources; }],
      ["request membership", (r) => { r.nativeCleanup.requests.pop(); }],
      ["terminal upstream sample", (r) => { r.upstreamLedger.terminal = null; }],
      ["real same-document counts", (r) => { r.steps.find((s) => s.action.kind === "filter").retired.owned = null; }],
    ]) {
      const raw = structuredClone(e); remove(raw);
      assert.equal(replayJSReplacement(raw, profile, settings).outcome, "unknown", name);
    }
    const sameDocumentLeak = structuredClone(cell);
    sameDocumentLeak.evidence.steps.find((r) => r.action.kind === "filter").retired.owned.listeners = 1;
    assert.throws(() => projectCase(sameDocumentLeak, profile, app, oracleSettings(settings)), /Native resources remain live/);
    e.nativeCleanup.retired.owned = e.nativeCleanup.before.scopes[0].owned;
    e.cleanup.nativePageScope = e.nativeCleanup;
    f.save(false); // Keep the original successful projection; edited raw evidence must not support it.
    const tampered = await f.check();
    assert.equal(tampered.outcome, "invalid");
    assert.match(tampered.invalid.join("; "), /stored JS document replacement proof differs/i);
  });
});

for (const js of [true, false]) test(`Nuxt marked Home must stay in its native document through the seal (JS ${js})`, { timeout: 60000 }, async (t) => {
  // Use the real marked loopback fixture and native journal, not the Nuxt
  // application/write fixtures. Enable the Nuxt URL and transition capture.
  const { enable } = PlatformLifecycle.prototype;
  t.mock.method(PlatformLifecycle.prototype, "enable", async function (...args) {
    this.contextConfiguration.nuxtDocumentResources = true;
    return await enable.apply(this, args);
  });
  const profile = plan.cases.find((p) => p.key === `fixture-en-US-desktop-${js ? "js" : "no-js"}`);
  const replay = (e) => (js ? replayJSReplacement : replayDocumentNavigation)(e, profile, settings);
  await documentFixture(profile, ({ evidence }) => {
    const good = { ...evidence, architecture: "nuxt" };
    const positive = replay(good);
    assert.equal(positive.outcome, "proved", positive.reason);
    const terminal = (e) => e.platformLifecycle.events.find((r) => r.event === "Target.getTargets" && r.phase === "terminal");
    const { target: frame } = good.platformLifecycle.target;
    const target = (e) => terminal(e).targets.find((r) => r.target === frame);
    const document = good.platformLifecycle.documents.find((r) => r.observer === good.nativeCleanup.landingResources.observer);
    assert.equal(target(good).urlSha256, document.identityObservation.documentSha256);
    const port = good.platformLifecycle.events.find((r) => r.event === "Network.requestWillBeSent"
      && r.path === profile.steps.at(-1).path && r.marketplaceLoopbackPort)?.marketplaceLoopbackPort;
    assert.ok(port);

    const unmarked = structuredClone(good);
    target(unmarked).urlSha256 = sha256(`http://127.0.0.1:${port}/`);
    assert.notEqual(target(unmarked).urlSha256, target(good).urlSha256);

    const replaced = structuredClone(good), journal = replaced.platformLifecycle, inventoryRow = terminal(replaced);
    const contexts = inventoryRow.observedContexts.filter((r) => r.frame === frame);
    assert.ok(contexts.some((r) => r.default && r.uniqueId === document.identityObservation.uniqueId));
    const context = { frame, context: Math.max(...journal.events.map((r) => r.context).filter(Number.isInteger)) + 1,
      uniqueId: "blank-default", default: true };
    const receivedAt = inventoryRow.startedAt;
    const blank = [
      ...contexts.map(({ context, uniqueId }) => ({ event: "Runtime.executionContextDestroyed", context, uniqueId, receivedAt })),
      { event: "Page.frameNavigated", frame, loader: "blank-loader", parent: null, navigationType: "Navigation", scheme: "about:", path: null, receivedAt },
      { event: "Runtime.executionContextCreated", ...context, receivedAt },
    ];
    journal.events.splice(journal.events.indexOf(inventoryRow), 0, ...blank);
    inventoryRow.observedContexts = [...inventoryRow.observedContexts.filter((r) => r.frame !== frame), context];
    Object.assign(target(replaced), { scheme: "about:", path: null, urlSha256: sha256("about:blank") });

    const afterInventory = structuredClone(good), tail = afterInventory.platformLifecycle;
    assert.ok(terminal(afterInventory).receivedAt < tail.boundaries.endedAt);
    tail.events.splice(tail.events.indexOf(terminal(afterInventory)) + 1, 0,
      ...blank.map((r) => ({ ...r, receivedAt: tail.boundaries.endedAt })));
    const history = structuredClone(good), historyJournal = history.platformLifecycle, historyInventory = terminal(history);
    historyJournal.events.splice(historyJournal.events.indexOf(historyInventory) + 1, 0, {
      event: "Page.navigatedWithinDocument", frame, loader: document.loader, navigationType: "historyApi",
      scheme: "http:", path: "/", urlSha256: target(unmarked).urlSha256, receivedAt: historyJournal.boundaries.endedAt,
    });
    const results = [unmarked, replaced, afterInventory, history].map((view) => {
      const { outcome, reason } = replay(view);
      return [outcome, reason];
    });
    assert.deepEqual(results, [
      ["unknown", "Nuxt marked Home did not remain the live document through the seal"],
      ["unknown", "Nuxt marked Home did not remain the live document through the seal"],
      ["unknown", "Nuxt marked Home did not remain the live document through the seal"],
      ["unknown", "Nuxt marked Home did not remain the live document through the seal"],
    ], "unmarked URL at inventory or the same document later; about:blank before or after inventory");
  }, { app: "tanstack-start" });
});

test("JS initial document resources qualify only with native destruction and exact target receipts", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture({ ...profile, fixtureDocumentResources: true }, async (cell, app) => {
    const e = cell.evidence, initial = e.steps[0].resources;
    assert.equal(initial.unattributed.listeners, 2);
    assert.equal(initial.unattributed.subscriptions, 1);
    assert.deepEqual(e.jsDocumentNavigationProof.initialDocumentResources, [profile.steps[0].id]);
    assert.deepEqual(initial.unattributedDetails.map((d) => d.documentTarget[2]).sort(),
      ["connected-element", "document", "document-element"]);
    assert.equal(cell.outcome, "captured", [...e.failures, ...e.gaps].join("; "));
    const { f, projected } = savedDocumentFixture(t, cell, app, profile);
    assert.equal(projected.outcome, "captured");
    assert.deepEqual((await f.check()).invalid, []);
    const replacement = e.steps[1];
    assert.notEqual(replacement.resources.realm, initial.realm);
    for (const [name, mutate] of [
      ["missing target identity", (r) => { delete r.steps[0].resources.unattributedDetails[0].documentTarget; }],
      ["new registration in the same realm", (r) => { r.steps[0].resources.unattributedDetails[0].documentTarget[0] += 1000; }],
      ["arbitrary timer", (r) => { r.steps[0].resources.unattributed.timers++; }],
      ["missing native destruction", (r) => {
        r.platformLifecycle.events = r.platformLifecycle.events.filter((v) =>
          !["Runtime.executionContextDestroyed", "Runtime.executionContextsCleared"].includes(v.event));
      }],
      ["tampered replacement binding", (r) => { r.steps[1].platformRetirement.realm = replacement.resources.realm; }],
    ]) {
      const changed = structuredClone(cell);
      mutate(changed.evidence);
      assert.equal(replayJSReplacement(changed.evidence, profile, settings).initialDocumentResources, undefined, name);
      assert.throws(() => projectCase(changed, profile, app, oracleSettings(settings)), /replacement proof differs/, name);
    }
    delete initial.unattributedDetails[0].documentTarget;
    f.save(false);
    assert.match((await f.check()).invalid.join("; "), /replacement proof differs/);
  });
});

test("JS document proof cannot clear a listener on a same-document retired root", { timeout: 60000 }, async () => {
  const planned = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  const [first, ...rest] = planned.steps;
  // The loopback control filters the first item before leaving its document.
  // It changes neither the address nor the native loader at the root swap.
  const profile = { ...planned, steps: [first, {
    ...first, id: first.id + "-local-filter", kind: "filter", query: { seller: "no-such-seller" },
  }, ...rest] };
  await documentFixture({ ...profile, fixtureDocumentResources: true, fixtureRetiredListener: true }, async (cell, app) => {
    const e = cell.evidence, [initial, swap] = e.steps;
    assert.equal(e.functionalChecksPassed, true, e.failures.join("; "));
    assert.equal(swap.resources.realm, initial.resources.realm);
    assert.equal(swap.retired.connected, false);
    assert.equal(swap.retired.owned.listeners, 1);
    assert.equal(swap.resources.unattributed.listeners, 2);
    assert.equal(e.jsDocumentNavigationProof.outcome, "proved", e.jsDocumentNavigationProof.reason);
    assert.equal(e.jsDocumentNavigationProof.initialDocumentResources, undefined);
    assert.ok(e.gaps.some((g) => g.includes("without provable marketplace ownership")));
    assert.equal(cell.outcome, "failed");
    assert.deepEqual(replayJSReplacement(e, profile, settings), e.jsDocumentNavigationProof);
    assert.throws(() => projectCase(cell, profile, app, oracleSettings(settings)), /Native failures or unresolved evidence gaps/);
  });
});

test("JS journey with real live landing work survives saved replay only as unsupported", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell, app) => {
    const e = cell.evidence, c = e.nativeCleanup;
    assert.equal(e.functionalChecksPassed, true);
    assert.equal(e.domChecksPassed, true);
    assert.equal(e.platformCleanupProof.outcome, "proved", "The old realm really was destroyed");
    assert.equal(c.retired.owned, null);
    assert.equal(c.terminalResources.unattributed.timers, 1, "Actual landing interval remains live");
    assert.equal(cell.outcome, "unsupported");
    assert.equal(cell.qualificationPassed, false);
    assert.equal(e.jsDocumentNavigationProof.outcome, "unknown");
    assert.match(e.jsDocumentNavigationProof.reason, /Live JS landing retains resources/);
    const { f, projected } = savedDocumentFixture(t, cell, app, profile);
    assert.equal(projected.outcome, "unsupported");
    assert.equal(projected.cleanup, null);
    const result = await f.check();
    assert.deepEqual(result.invalid, []);
    const replayed = result.cells.find((c) => c.app === app && c.case === profile.key);
    assert.equal(replayed.outcome, "unsupported");
    assert.ok(replayed.blocked.some((r) => /Native JS document replacement unproved: Live JS landing retains resources/.test(r)));
  }, { app: "react-router", busyLanding: true });
});

test("saved JS cleanup cannot hide a real post-settlement GET in a same-document action", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell, app) => {
    const e = cell.evidence, c = e.nativeCleanup;
    assert.equal(cell.outcome, "unsupported");
    assert.equal(e.functionalChecksPassed, true);
    assert.equal(e.domChecksPassed, true);
    const network = reconcileNativeNetwork(e, false);
    assert.equal(network.outcome, "reconciled", network.reasons.join("; "));
    const native = network.requests.find((r) => r.dispatch.path === "/late-cleanup");
    assert.equal(native.dispatch.method, "GET");
    assert.equal(native.response.status, 200);
    assert.equal(native.terminal.event, "Network.loadingFinished");
    assert.ok(native.dispatch.receivedAt > c.landingSettledAt);
    assert.ok(native.body.receivedAt <= e.platformLifecycle.boundaries.endedAt);
    const late = e.requestLedger.find((r) => r.path === "/late-cleanup");
    assert.ok(late.completed);
    assert.ok(!c.requests.some((r) => r.id === late.id));
    assert.match(e.jsDocumentNavigationProof.reason, /Native request dispatched after JS cleanup landing settled/);
    const { f } = savedDocumentFixture(t, cell, app, profile);
    const honest = await f.check();
    assert.deepEqual(honest.invalid, []);
    const replayed = honest.cells.find((r) => r.app === app && r.case === profile.key);
    assert.equal(replayed.outcome, "unsupported");
    assert.ok(replayed.blocked.some((r) => /Native request dispatched after JS cleanup landing settled/.test(r)));

    // Change the semantic assignment and refresh its derived claims, but leave the
    // actual native dispatch/body/terminal receipts and landing cutoff intact.
    const filter = e.steps.find((r) => r.action.kind === "filter");
    assert.equal(filter.retired.probeAvailable, true);
    filter.requests.push(late);
    e.jsDocumentNavigationProof = { outcome: "proved", reason: null,
      actions: e.steps.filter((r) => r.platformRetirement).map((r) => r.action.id), cleanup: true };
    e.requestReconciliation = reconcileRequests(e, null, e.jsDocumentNavigationProof);
    assert.equal(e.requestReconciliation.outcome, "reconciled");
    e.gaps = [];
    Object.assign(cell, { outcome: "captured", qualificationPassed: true, reason: undefined });
    f.save();
    const reassigned = await f.check();
    assert.equal(reassigned.outcome, "invalid", JSON.stringify({ invalid: reassigned.invalid,
      cell: reassigned.cells.find((r) => r.app === app && r.case === profile.key) }));
    assert.match(reassigned.invalid.join("; "), /stored JS document replacement proof differs/i);
  }, { lateLanding: true });
});

test("a normal Home fetch after the native cutoff is retained only as tail evidence", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell, app) => {
    const e = cell.evidence, c = e.nativeCleanup;
    const original = e.platformLifecycle, closed = e.harnessClosedLifecycle;
    const end = original.boundaries.endedAt, seal = e.requestLedgerEndedAt;
    assert.equal(e.functionalChecksPassed, true);
    assert.equal(e.domChecksPassed, true);
    assert.equal(e.cleanup.contextClosed, true);
    assert.ok(c.landingSettledAt < end && end < seal);
    assert.deepEqual(closed.events.slice(0, original.events.length), original.events);
    const homes = original.documents.filter((d) => d.observer === c.landingResources.observer && d.path === "/");
    assert.equal(homes.length, 1);
    const [home] = homes;
    assert.equal(home.realm, c.terminalResources.realm);
    assert.equal(home.scope, c.terminalResources.scope);
    assert.deepEqual(closed.target, original.target);
    const tail = e.lateHomeTail;
    assert.ok(tail, "Final drain did not capture a separate native anchor");
    const { eventCount, startedAt, sealedAt, deadline, clock: tailClock, census: tailTargets } = tail;
    assert.deepEqual([tailClock, tailTargets].map((r) => [r.event, r.phase]), [["native-clock-sample", "tail-native-clock"], ["Target.getTargets", "tail"]]);
    const journal = { ...closed, events: closed.events.slice(0, eventCount),
      observationFailures: closed.observationFailures.filter((r) => r.at <= sealedAt) };
    const ordered = (...times) => times.every((at, i) => Number.isFinite(at) && (!i || times[i - 1] <= at));
    assert.ok(ordered(end, deadline - settings.maxCleanupMs, e.upstreamLedger.terminal.startedAt,
      e.upstreamLedger.terminal.finishedAt, seal, startedAt, tailClock.startedAt, tailClock.receivedAt,
      tailTargets.startedAt, tailTargets.receivedAt, sealedAt, deadline));
    assert.deepEqual(journal.boundaries, original.boundaries, "Tail does not replace the original cutoff");
    assert.deepEqual(journal.target, original.target);
    assert.deepEqual(journal.observationFailures, original.observationFailures);
    assert.deepEqual(journal.events.slice(0, original.events.length), original.events);
    assert.deepEqual(closed.events.slice(0, journal.events.length), journal.events);
    assert.ok(journal.events.every((r) => r.receivedAt <= sealedAt));
    // A request racing the two samplers, or appearing after the seal, cannot
    // be counted as a completed member of this bounded tail.
    const networkEvent = (r) => r.event.startsWith("Network.") || /^(native-response-body|native-document-body)$/.test(r.event);
    assert.ok(!closed.events.slice(tail.eventCount).some(networkEvent));
    assert.ok(closed.observationFailures.some((r) => r.phase === "page-session-closed" && r.at > sealedAt));
    assert.ok(journal.observationFailures.every((r) => r.at <= sealedAt));
    const [binding, ...otherBindings] = original.realms.filter((r) => r.realm === home.realm);
    assert.deepEqual(otherBindings, []);
    assert.deepEqual([binding.frame, binding.loader, binding.uniqueId], [home.frame, home.loader, home.identityObservation.uniqueId]);
    assert.equal(tailTargets.targets.filter((r) => r.target === journal.target.target && r.context === journal.target.context && r.type === "page").length, 1);
    assert.deepEqual(tailTargets.observedContexts.filter((r) => r.default && r.frame === home.frame),
      [{ context: binding.context, uniqueId: binding.uniqueId, frame: binding.frame, default: true }]);
    assert.equal(journal.events.findLast((r) => r.event === "Page.frameNavigated" && r.frame === home.frame).loader, home.loader);

    const checkFetch = (journal, path, expectedBody) => {
      const [d, ...others] = journal.events.filter((r) => r.event === "Network.requestWillBeSent" && r.path === path);
      assert.ok(d);
      assert.deepEqual(others, []);
      assert.deepEqual([d.frame, d.loader, d.document.urlSha256], [home.frame, home.loader, home.identityObservation.documentSha256]);
      assert.deepEqual([d.method, d.type, d.sameDocumentOrigin, d.initiator.type], ["GET", "Fetch", true, "script"]);
      const byId = (type) => {
        const matches = journal.events.filter((r) => r.event === type && r.request === d.request);
        assert.equal(matches.length, 1);
        return matches[0];
      };
      const stack = byId("Network.requestWillBeSentExtraInfo");
      const response = byId("Network.responseReceived"), terminal = byId("Network.loadingFinished"), body = byId("native-response-body");
      assert.equal(stack.at, response.timing.requestTime);
      assert.deepEqual([response.frame, response.loader, response.type, response.status], [d.frame, d.loader, d.type, 200]);
      assert.ok(!journal.events.some((r) => r.event === "Network.loadingFailed" && r.request === d.request));
      assert.deepEqual([body.dispatchAt, body.frame, body.loader, body.urlSha256, body.method, body.status],
        [d.at, d.frame, d.loader, d.urlSha256, d.method, response.status]);
      assert.ok(d.receivedAt <= response.receivedAt && terminal.at >= d.at
        && terminal.receivedAt <= body.queuedAt && body.queuedAt <= body.startedAt && body.startedAt <= body.receivedAt
        && body.receivedAt - body.queuedAt <= 1000);
      const play = e.requestLedger.filter((r) => r.urlSha256 === d.urlSha256 && r.method === d.method && r.resource === "fetch");
      assert.equal(play.length, 1);
      assert.deepEqual([play[0].status, play[0].completed, play[0].failure, play[0].captureError], [200, true, null, undefined]);
      assert.deepEqual([play[0].bodySha256, play[0].bytes.decodedBody], [body.bodySha256, body.bytes]);
      assert.deepEqual([body.bodySha256, body.bytes], [sha256(expectedBody), Buffer.byteLength(expectedBody)]);
      assert.deepEqual(e.harnessClosedRequestLedger.filter((r) => r.id === play[0].id), play);
      return { dispatch: d, terminal, body };
    };
    const inside = checkFetch(original, "/late-cleanup", "Late work finished");
    const outside = checkFetch(journal, "/tail-cleanup", "Tail work finished");
    assert.ok(c.landingSettledAt < inside.dispatch.receivedAt && inside.body.receivedAt <= end);
    assert.ok(end < outside.dispatch.receivedAt && outside.body.receivedAt <= startedAt);
    assert.ok(!original.events.some((r) => r.request === outside.dispatch.request));
    const originalClock = original.events.find((r) => r.event === "native-clock-sample" && r.phase === "terminal-native-clock");
    assert.ok(inside.terminal.at <= originalClock.at && originalClock.at < outside.dispatch.at);
    assert.ok(ordered(outside.dispatch.at, outside.terminal.at, tailClock.at));
    assert.ok(!closed.events.some((r) => r.receivedAt > end && (r.event === "native-clock-sample" || r.event === "Target.getTargets")));
    assert.deepEqual(e.networkFailures, []);
    assert.deepEqual(e.runtimeErrors, []);
    assert.equal(e.upstreamReconciliation.outcome, "reconciled");

    assert.equal(e.platformCleanupProof.outcome, "proved", "Original cutoff proves the old realm was destroyed");
    const originalWorkers = replayWorkerAbsence(original);
    assert.equal(originalWorkers.status, "verified", originalWorkers.blocked.join("; "));
    assert.equal(replayPeerApplicability(original, originalWorkers).status, "verified");
    const network = reconcileNativeNetwork(e, false);
    assert.equal(network.outcome, "unknown");
    assert.ok(network.reasons.includes("Native/semantic request methods/paths/status/bodies/failures differ"));
    assert.equal(replayPeerApplicability(closed, replayWorkerAbsence(closed)).status, "blocked");
    // Diagnose just the pre-close extension with the original native bounds.
    const throughSeal = { ...closed, events: closed.events.filter((r) => r.receivedAt <= seal),
      observationFailures: closed.observationFailures.filter((r) => r.at <= seal) };
    const peers = replayPeerApplicability(throughSeal, replayWorkerAbsence(throughSeal));
    assert.ok(peers.blocked.includes("native-network-event-outside-clock"), peers.blocked.join("; "));
    const { f } = savedDocumentFixture(t, cell, app, profile);
    const hashes = treeHashes(f.folder);
    const saved = await f.check();
    assert.deepEqual(treeHashes(f.folder), hashes);
    assert.deepEqual(saved.invalid, []);
    const replayed = saved.cells.find((r) => r.app === app && r.case === profile.key);
    assert.equal(replayed.outcome, "unsupported");
    assert.ok(replayed.blocked.includes("Native JS document replacement unproved: Native/semantic request methods/paths/status/bodies/failures differ"));
    assert.equal(saved.outcome, "blocked");
    assert.equal(cell.qualificationPassed, false);
    delete e.lateHomeTail;
    f.save();
    const unmarked = treeHashes(f.folder);
    assert.deepEqual(await f.check(), saved, "Without the optional receipt the same strict result replays");
    assert.deepEqual(treeHashes(f.folder), unmarked);
    e.lateHomeTail = tail;

    // Test the reusable transport/census seam, not a saved or qualified view.
    // Move neither the producer's cutoff nor its original resource checkpoint.
    const throughAnchor = {
      ...journal, boundaries: { ...journal.boundaries, endedAt: sealedAt },
      events: [...journal.events.filter((r) => !(
        r.event === "native-clock-sample" && r.phase === "terminal-native-clock"
        || r.event === "Target.getTargets" && r.phase === "terminal")),
      { ...tailClock, phase: "terminal-native-clock" }, { ...tailTargets, phase: "terminal" }].sort((a, b) => a.receivedAt - b.receivedAt),
    };
    const view = { ...e, platformLifecycle: throughAnchor };
    const matched = reconcileNativeNetwork(view, false);
    assert.equal(matched.outcome, "reconciled", matched.reasons.join("; "));
    assert.equal(matched.requests.length, e.requestLedger.length);
    const tailWorkers = replayWorkerAbsence(throughAnchor);
    assert.equal(tailWorkers.status, "verified", tailWorkers.blocked.join("; "));
    const tailPeer = replayPeerApplicability(throughAnchor, tailWorkers, matched);
    assert.equal(tailPeer.status, "verified", tailPeer.blocked.join("; "));
    assert.equal(tailPeer.applicability, "empty-set");
    assert.ok(c.terminalResources.at < sealedAt, "The actual terminal checkpoint was not taken at the tail seal");
    const strict = replayJSReplacement(view, profile, settings);
    assert.equal(strict.outcome, "unknown");
    assert.equal(strict.reason, "JS replacement native observation is unbounded");
    assert.equal(replayJSReplacement({ ...view, requestLedgerEndedAt: sealedAt }, profile, settings).reason,
      "JS cleanup landing/terminal observation is unbounded");

    const withEvents = (filter) => ({ ...throughAnchor, events: throughAnchor.events.filter(filter) });
    const without = (filter) => ({ ...view, platformLifecycle: withEvents((r) => !filter(r)) });
    const tailBody = (r) => r.event === "native-response-body" && r.request === outside.dispatch.request;
    assert.equal(reconcileNativeNetwork(without(tailBody), false).outcome, "unknown");
    assert.equal(reconcileNativeNetwork(without((r) => r.event === "native-clock-sample" && r.phase === "terminal-native-clock"), false).outcome, "unknown");
    assert.equal(replayWorkerAbsence(withEvents((r) => r.event !== "Target.getTargets" || r.phase !== "terminal")).status, "blocked");
    assert.equal(reconcileNativeNetwork({ ...view, requestLedger: e.requestLedger.filter((r) => r.urlSha256 !== outside.dispatch.urlSha256) }, false).outcome, "unknown");
    const staleCensus = structuredClone(throughAnchor);
    const census = staleCensus.events.find((r) => r.event === "Target.getTargets" && r.phase === "terminal");
    census.targets.find((r) => r.target === original.target.target).context = "other-loopback-context";
    assert.equal(replayWorkerAbsence(staleCensus).status, "blocked");
    const pastAnchor = structuredClone(view);
    const pastTerminal = pastAnchor.platformLifecycle.events.find((r) => r.event === "Network.loadingFinished" && r.request === outside.dispatch.request);
    pastTerminal.receivedAt = sealedAt + 1;
    pastAnchor.platformLifecycle.events.sort((a, b) => a.receivedAt - b.receivedAt);
    assert.equal(reconcileNativeNetwork(pastAnchor, false).outcome, "unknown");

    // Conservation is not authorization: even a coherently paired write is
    // outside a future GET-only disposition. This mutates no real requests.
    const write = structuredClone(view);
    for (const r of write.platformLifecycle.events)
      if (tailBody(r) || r.event === "Network.requestWillBeSent" && r.request === outside.dispatch.request) r.method = "POST";
    write.requestLedger.find((r) => r.urlSha256 === outside.dispatch.urlSha256).method = "POST";
    assert.equal(reconcileNativeNetwork(write, false).outcome, "reconciled");
    assert.equal(replayJSReplacement(write, profile, settings).outcome, "unknown");

    // The separately observed phases are not accepted as part of a historical
    // journal, even if they arrive in order and precede context closure.
    e.harnessClosedLifecycle = { ...closed,
      events: [...closed.events, tailClock, tailTargets].sort((a, b) => a.receivedAt - b.receivedAt) };
    f.save();
    const appended = await f.check();
    assert.equal(appended.outcome, "invalid");
    assert.ok(appended.invalid.some((reason) => reason.includes("Unknown lifecycle inventory/clock phase")));
    e.harnessClosedLifecycle = closed;
    const sealedFolder = join(f.folder, "sealed-cell");
    mkdirSync(sealedFolder);
    const store = new EvidenceStore(sealedFolder), index = plan.cases.indexOf(profile);
    const raw = retainCell(store, app, index, cell);
    const manifest = store.seal(), reader = openEvidence(sealedFolder);
    const cells = [...f.summary.cells[app]]; cells[index] = raw;
    const decoded = cellReader({ schema: recordSchema, cells: { [app]: cells } }, reader)(raw, app);
    assert.deepEqual(decoded.evidence.lateHomeTail, tail);
    assert.deepEqual(decoded.evidence.nativeCleanup.terminalResources, c.terminalResources);
    assert.deepEqual(reader.finish(), manifest);
    const tailProof = replayLateHomeTail(e, settings.maxCleanupMs);
    assert.ok(tailProof.network, tailProof.reason);
    const removed = structuredClone(e);
    lateHomeTeardownDetach(removed, "remove");
    const removedProof = replayLateHomeTail(removed, settings.maxCleanupMs);
    assert.ok(removedProof.network, removedProof.reason);
    const replacement = replayJSReplacement(e, profile, settings, { lateHome: tailProof });
    assert.equal(replacement.outcome, "proved", replacement.reason);
  }, { lateLanding: true, afterCutoff: true, owner: t });
});

test("an exact late Home GET can finish across the original native cutoff", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell) => {
    const e = cell.evidence, original = e.platformLifecycle, closed = e.harnessClosedLifecycle;
    const dispatch = original.events.find((r) => r.event === "Network.requestWillBeSent" && r.path === "/late-cleanup");
    assert.ok(dispatch && dispatch.receivedAt > e.nativeCleanup.landingSettledAt);
    assert.equal(e.platformCleanupProof.outcome, "unknown", "The original receipt must not claim complete coverage");
    assert.ok(!original.events.some((r) => r.event === "Network.loadingFinished" && r.request === dispatch.request));
    assert.ok(closed.events.some((r) => r.event === "Network.loadingFinished" && r.request === dispatch.request
      && r.receivedAt > original.boundaries.endedAt));
    assert.equal(cell.qualificationPassed, false);
    const tail = replayLateHomeTail(e, settings.maxCleanupMs);
    assert.ok(tail.network, tail.reason);
    const replacement = replayJSReplacement(e, profile, settings, { lateHome: tail });
    assert.equal(replacement.outcome, "proved", replacement.reason);
    const cutoffReason = "Late Home network receipts contradict the original cutoff";
    const beforeCutoff = structuredClone(e);
    const lastOriginal = original.events.at(-1).receivedAt, ended = original.boundaries.endedAt;
    assert.ok(lastOriginal < ended);
    beforeCutoff.harnessClosedLifecycle.events[original.events.length].receivedAt = (lastOriginal + ended) / 2;
    assert.equal(replayLateHomeTail(beforeCutoff, settings.maxCleanupMs).reason, cutoffReason);
    const afterClock = structuredClone(e);
    const clock = original.events.find((r) => r.event === "native-clock-sample" && r.phase === "terminal-native-clock");
    const responseIndex = original.events.findIndex((r) => r.event === "Network.responseReceived" && r.request === dispatch.request);
    assert.ok(responseIndex >= 0 && original.events[responseIndex].receivedAt <= clock.startedAt);
    for (const journal of [afterClock.platformLifecycle, afterClock.harnessClosedLifecycle])
      journal.events[responseIndex].at = (clock.at + e.lateHomeTail.clock.at) / 2;
    assert.equal(replayLateHomeTail(afterClock, settings.maxCleanupMs).reason, cutoffReason);
    const clockGap = structuredClone(e);
    const initialIndex = original.events.findIndex((r) => r.event === "native-clock-sample" && r.phase === "initial-native-clock");
    const initial = original.events[initialIndex];
    const inconsistentAt = clock.at + (initial.receivedAt - clock.startedAt) / 1000 + 0.000001;
    assert.ok(inconsistentAt < clock.at);
    for (const journal of [clockGap.platformLifecycle, clockGap.harnessClosedLifecycle])
      journal.events[initialIndex].at = inconsistentAt;
    assert.equal(replayLateHomeTail(clockGap, settings.maxCleanupMs).reason, "Late Home native clock samples have no common offset");
    const latestAtDelivery = (row) => Math.min(...[clock, e.lateHomeTail.clock]
      .map((sample) => sample.at + (row.receivedAt - sample.startedAt) / 1000));
    const impossibleResponse = structuredClone(e);
    const response = original.events[responseIndex], badResponseAt = latestAtDelivery(response) + 0.000001;
    for (const journal of [impossibleResponse.platformLifecycle, impossibleResponse.harnessClosedLifecycle])
      journal.events[responseIndex].at = badResponseAt;
    assert.equal(replayLateHomeTail(impossibleResponse, settings.maxCleanupMs).reason, cutoffReason);
    const impossibleTerminal = structuredClone(e);
    const terminal = impossibleTerminal.harnessClosedLifecycle.events.find((r) => r.event === "Network.loadingFinished" && r.request === dispatch.request);
    terminal.at = latestAtDelivery(terminal) + 0.000001;
    assert.equal(replayLateHomeTail(impossibleTerminal, settings.maxCleanupMs).reason, cutoffReason);
    const missing = structuredClone(e);
    const at = missing.harnessClosedLifecycle.events.findIndex((r) => r.event === "Network.loadingFinished" && r.request === dispatch.request);
    missing.harnessClosedLifecycle.events.splice(at, 1);
    missing.lateHomeTail.eventCount--;
    assert.equal(replayLateHomeTail(missing, settings.maxCleanupMs).network, undefined);
  }, { lateLanding: true, afterCutoff: "crossing", owner: t });
});

test("the optional Home tail does not anchor a real late write", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell) => {
    const e = cell.evidence;
    const write = e.requestLedger.find((r) => r.path === "/tail-cleanup");
    assert.deepEqual([write.method, write.status, write.completed], ["POST", 200, true]);
    assert.ok(e.harnessClosedLifecycle.events.some((r) => r.event === "native-response-body" && r.method === "POST"
      && r.urlSha256 === write.urlSha256 && r.receivedAt > e.platformLifecycle.boundaries.endedAt));
    assert.equal(e.lateHomeTail, undefined);
    assert.equal(cell.qualificationPassed, false);
  }, { lateLanding: true, afterCutoff: "POST", owner: t });
});

test("a real Home GET after the optional anchor leaves no saved tail", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  const { captureLateHomeAnchor } = PlatformLifecycle.prototype;
  let sampled;
  t.mock.method(PlatformLifecycle.prototype, "captureLateHomeAnchor", async function (...args) {
    return (sampled = await captureLateHomeAnchor.apply(this, args));
  });
  await documentFixture(profile, async (cell) => {
    const e = cell.evidence;
    assert.ok(sampled, "The production anchor was taken before the fixture initiated another request");
    assert.equal(e.requestLedger.some((r) => r.path === "/close-cleanup"), false);
    const afterSeal = e.harnessClosedRequestLedger.find((r) => r.path === "/close-cleanup");
    assert.deepEqual([afterSeal.method, afterSeal.status, afterSeal.completed], ["GET", 200, true]);
    assert.ok(e.harnessClosedLifecycle.events.slice(sampled.eventCount).some((r) => r.event === "Network.requestWillBeSent"
      && r.urlSha256 === afterSeal.urlSha256 && r.receivedAt > sampled.sealedAt));
    assert.equal(e.cleanup.contextClosed, true);
    assert.equal(e.lateHomeTail, undefined);
    assert.equal(cell.qualificationPassed, false);
  }, { lateLanding: true, afterCutoff: "closing", owner: t });
});

test("a real pageerror after the request ledger snapshot leaves no saved Home tail", { timeout: 60000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture(profile, async (cell) => {
    const e = cell.evidence;
    assert.deepEqual(e.runtimeErrors, [], "The original request ledger predates the uncaught error");
    assert.equal(e.cleanup.contextClosed, true);
    assert.equal(Object.hasOwn(e, "lateHomeTail"), false, "The uncaught error did not withhold the tail");
    assert.equal(cell.qualificationPassed, false);
  }, { lateLanding: true, afterCutoff: "pageerror", owner: t });
});

function lateHomeTeardownDetach(e, reason) {
  const { events, observationFailures, target } = e.harnessClosedLifecycle;
  const existing = events.slice(e.lateHomeTail.eventCount).find((r) => r.event === "Page.frameDetached" && r.frame === target.target);
  if (existing) {
    assert.equal(existing.reason, "remove");
    existing.reason = reason;
  } else {
    // CDP can close the whole page without a root detach event. Place the
    // independent remove/swap control at the retained page-session close time.
    const receivedAt = observationFailures.find((r) => r.phase === "page-session-closed").at;
    const index = events.findIndex((r) => r.receivedAt > receivedAt);
    events.splice(index < 0 ? events.length : index, 0, { event: "Page.frameDetached", receivedAt, frame: target.target, reason });
  }
}

async function sealedDocumentFixture(t, { app, scenario = {}, retirement }) {
  // Real loopback/CDP, readback and typed DOM receipts. Docker wrapper events
  // are explicit synthetic controls, not evidence of a contender or host run.
  const { captureSources } = await import("../workloads/isolated/contract.mjs");
  const { captureBuildContext, captureSource, captureTools } = await import("./native-source.mjs");
  const { captureLiveInputs } = await import("./run.mjs");
  const { ExecutionLedger, participantSnapshot } = await import("./native-execution.mjs");
  const base = mkdtempSync(join(tmpdir(), "browser-landing-control-"));
  t.after(() => { assert.equal(dirname(resolve(base)), resolve(tmpdir())); rmSync(base, { recursive: true, force: true }); });
  const store = new EvidenceStore(base), profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  const measured = execFileSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).trim();
  const startedAt = Date.now(), summary = unavailable(), task = summary.task, binding = captureSources(measured);
  Object.assign(summary, { startedAt: new Date(startedAt).toISOString(), complete: true, failures: [] });
  summary.code.commit = measured;
  Object.assign(summary.options, { apps: [app], cases: [profile.key], build: true });
  const input = captureLiveInputs(store, binding), tool = captureTools(store, { browserExecutable: chromium.executablePath() });
  const targets = { [app]: { image: `${task}-${app}`, readback: { path: "/api/alerts" } } };
  summary.targetsSha256 = sha256(JSON.stringify(targets));
  summary.browser = { engine: "chromium", version: "loopback-control", playwright: tool.packages.find((p) => p.name === "playwright").version,
    executable: chromium.executablePath(), executableSha256: tool.browser.sha256, launch: { headless: true } };
  const context = captureBuildContext(store, measured, app), imageId = `sha256:${"b".repeat(64)}`, cid = "d".repeat(64);
  const buildPath = app === "corten" ? repo : join(repo, "bench", "fullstack", "apps", app), stamp = summary.startedAt;
  summary.builds[app] = { image: targets[app].image, context: buildPath, dockerfile: join(buildPath, context.dockerfile), commit: measured, dirty: false,
    sourceSnapshot: sha256(JSON.stringify({ diff: "", untracked: [] })), originalImageId: imageId, passed: true, nativeContext: store.record(`build-${app}`, context) };
  summary.images[app] = { id: imageId, repoDigests: [], created: stamp, architecture: "amd64", os: "linux",
    builtCommit: measured, builtDirty: "false", imageSourceVerified: true, sourceTreeSha256: "c".repeat(64), buildContextSha256: context.body.sha256 };
  const native = summary.native = { schema: "native-browser-run/v2", source: store.record("source", captureSource(store, measured)),
    sourceBinding: store.record("source-binding", binding), inputsBefore: store.record("inputs-before", input), inputsAfter: store.record("inputs-after", input),
    toolsBefore: store.record("tools-before", tool), toolsAfter: store.record("tools-after", tool),
    execution: null, targets: store.record("targets", targets), contexts: [], browserTerminal: null, manifest: null };
  const observation = { store, contexts: native.contexts, byContext: new Map(), byRequest: new Map(), app, case: profile.key, round: "w1", source: profile.source };
  let cell;
  await documentFixture(profile, (raw) => { cell = raw; }, { app, observation, owner: t, ...scenario });
  assert.equal(cell.evidence.platformCleanupProof.outcome, retirement);
  native.browserTerminal = observation.browserTerminal;
  cell.evidence.provenance = { containerId: cid, imageId, startedAt: stamp, source: profile.source, stillSameProcess: true,
    configuration: { cpus: 1, memoryBytes: 2 ** 30, marketplaceSource: profile.source, fixtureSha256: summary.fixtureSha256 } };
  const image = { Id: imageId, Config: { Entrypoint: ["node"], Cmd: ["loopback-fixture"] } };
  const docker = { Id: cid, Name: "/test-loopback", Image: imageId, Config: { ...image.Config, Env: [`MARKETPLACE_SOURCE=${profile.source}`],
    Labels: { "agent.owner": "codex", "agent.task": task } }, RestartCount: 0, Mounts: [],
    HostConfig: { NanoCpus: 1000000000, CpuQuota: 0, CpuPeriod: 0, CpusetCpus: "", Memory: 2 ** 30, MemorySwap: 2 ** 31,
      ShmSize: 64 * 2 ** 20, PidsLimit: null, NetworkMode: "bridge" },
    State: { Status: "created", Running: false, Paused: false, Restarting: false, OOMKilled: false, Dead: false, Pid: 0, ExitCode: 0, StartedAt: "", FinishedAt: "" } };
  const exec = new ExecutionLedger(store, { task, commit: measured, startedAt });
  const participant = { event: "participant", role: "application", app, case: profile.key };
  exec.append({ event: "command", operation: "build", role: "artifact", app, case: null, code: 0, id: imageId, at: startedAt });
  exec.append({ event: "created", kind: "image", id: imageId, owned: true, at: startedAt });
  exec.append({ ...participant, phase: "created", at: startedAt, snapshot: participantSnapshot(docker, image) });
  exec.append({ event: "command", operation: "start", role: "application", app, case: profile.key, code: 0, id: cid, at: startedAt });
  Object.assign(docker.State, { Status: "running", Running: true, Pid: 123, StartedAt: stamp });
  const running = participantSnapshot(docker, image), end = Date.now();
  exec.append({ ...participant, phase: "running", at: startedAt, snapshot: running });
  exec.append({ event: "browser-window", app, case: profile.key, startedAt: observation.caseStartedAt, endedAt: observation.caseEndedAt, at: observation.caseEndedAt });
  exec.append({ ...participant, phase: "terminal", at: end, snapshot: running });
  for (const [kind, id] of [["container", cid], ["image", imageId]]) exec.append({ event: "remove", kind, id, code: 0, at: end });
  for (const kind of ["container", "network", "image", "volume"]) for (const scope of ["all", "owned"])
    exec.append({ event: "inventory", kind, scope, code: 0, ids: [], at: end });
  native.execution = exec.finish({ endedAt: end });
  summary.finishedAt = new Date(end).toISOString();
  const index = plan.cases.indexOf(profile);
  const check = async (change) => {
    const raw = structuredClone(cell), saved = structuredClone(summary);
    change?.(raw.evidence);
    saved.cells[app][index] = raw;
    const exported = exportBrowserCaptures(saved, records);
    const folder = mkdtempSync(join(base, "variant-"));
    try {
      const variant = new EvidenceStore(folder);
      for (const ref of store.files.values()) copyFileSync(join(base, ref.path), join(folder, ref.path));
      Object.assign(variant, { records: { ...store.records }, files: new Map(store.files), structured: new Set(store.structured), total: store.total });
      saved.cells[app][index] = retainCell(variant, app, index, raw);
      saved.schema = recordSchema;
      saved.native.manifest = variant.seal();
      mkdirSync(join(folder, "captures"));
      for (const [candidate, capture] of Object.entries(exported.captures)) pretty(join(folder, "captures", `${candidate}.json`), capture);
      pretty(join(folder, "captures", "manifest.json"), exported.manifest);
      saved.strictCaptureExport = { manifest: "captures/manifest.json",
        functionalPassed: Object.values(exported.manifest.reports).every((r) => r.validation.functionalPassed), readyForLoad: false };
      pretty(join(folder, "summary.json"), saved); writeFileSync(join(folder, "marketplace.json"), JSON.stringify(records));
      writeFileSync(join(folder, `build-${app}.log`), "Synthetic execution receipt; no image was built by this test.\n");
      return await validateSaved({ folder, round: "w1", commit: measured });
    } finally { assert.equal(dirname(resolve(folder)), resolve(base)); rmSync(folder, { recursive: true, force: true }); }
  };
  return { check, selected: (r) => r.cells.find((c) => c.app === app && c.case === profile.key), cell, profile };
}

async function sealedLandingFailure(t, { failure, complete = true, ...fixtureOptions }) {
  const { check, selected, profile } = await sealedDocumentFixture(t, fixtureOptions);
  const result = await check();
  const actual = selected(result);
  assert.equal(actual?.disposition, complete ? "observed-target-failure" : "proof-missing",
    JSON.stringify({ invalid: result.invalid, blocked: result.blocked, cell: actual }));
  assert.equal(actual.qualificationPassed, false);
  assert.deepEqual(actual.derived.semanticFailures, complete ? [failure] : []);
  if (!complete) assert.ok(actual.blocked.includes(failure));
  assert.equal(result.selectedComplete, complete);
  assert.equal(result.qualificationPassed, false);
  return { check, selected, profile };
}

test("sealed Chromium TanStack capture requires the exact document registration proof", { timeout: 600000 }, async (t) => {
  const { check, selected, cell, profile } = await sealedDocumentFixture(t, { app: "tanstack-start", retirement: "proved" });
  const e = cell.evidence;
  assert.equal(cell.outcome, "captured", [...e.failures, ...e.gaps].join("; "));
  assert.equal(e.architecture, "tanstack-start");
  assert.deepEqual(e.jsDocumentNavigationProof.replacementDocumentResources, profile.steps.map((step) => step.id));
  assert.deepEqual(e.steps[0].resources.unattributedDetails.map((d) => d.documentTarget[2]).sort(), ["document", "window"]);
  assert.equal(e.platformLifecycle.events.filter((event) => event.event === "Network.requestWillBeSent"
    && event.type === "Document" && event.path === "/" && event.replacementHome === true).length, 1);
  assert.ok(e.nativeCleanup.requests.every((r) => r.resource !== "script"), "Home must be script-free");
  const wrongOrigin = structuredClone(e);
  const originReads = wrongOrigin.platformLifecycle.events.filter((event) => event.marketplaceLoopbackPort);
  assert.ok(originReads.length > 0);
  for (const event of originReads) event.marketplaceLoopbackPort = event.marketplaceLoopbackPort === 1 ? 2 : 1;
  assert.equal(replayJSReplacement(wrongOrigin, profile, settings).reason, "Exact Marketplace cleanup landing not observed");
  const result = await check();
  assert.deepEqual(result.invalid, []);
  assert.equal(result.selectedComplete, true, JSON.stringify({ blocked: result.blocked, cell: selected(result) }));
  assert.equal(selected(result).disposition, "qualified");
  assert.equal(result.qualificationPassed, false, "A single sealed cell cannot qualify the matrix");
  const changed = await check((raw) => { raw.steps[0].resources.unattributedDetails[0].documentTarget[0] += 1000; });
  assert.match(changed.invalid.join("; "), /stored JS document replacement proof differs/i);
  assert.equal(changed.selectedComplete, false);
  assert.equal(changed.qualificationPassed, false);
});

test("sealed Chromium retired Corten Home cancellation completes only through exact context close", { timeout: 600000 }, async (t) => {
  const { check, selected } = await sealedLandingFailure(t, {
    app: "corten", scenario: { runtimeLanding: "abort" }, retirement: "proved", failure: oldHomeCancellation,
  });
  for (const change of [
    (e) => { delete e.harnessClosedErrors; },
    (e) => { e.harnessClosedErrors.runtime = 1; },
    (e) => {
      const events = e.harnessClosedLifecycle.events, target = e.platformLifecycle.target;
      assert.ok(events.slice(e.platformLifecycle.events.length).some((r) => r.event === "Target.targetDestroyed" && r.target === target.target));
      events.push({ event: "Target.targetInfoChanged", receivedAt: events.at(-1).receivedAt, target: target.target, context: target.context, type: "page" });
    },
    (e) => {
      e.nativeCleanup.after.unsupported.push("Unknown independent resource");
      e.cleanup.nativePageScope = structuredClone(e.nativeCleanup);
    },
  ]) {
    const refused = await check(change);
    assert.equal(refused.selectedComplete, false);
    assert.equal(selected(refused)?.disposition, "proof-missing");
    assert.equal(selected(refused)?.qualificationPassed, false);
  }
});

test("sealed Chromium late Home cannot reuse an independent readback observer", { timeout: 600000 }, async (t) => {
  const { check, selected } = await sealedLandingFailure(t, {
    app: "react-router", scenario: { lateLanding: true, afterCutoff: "crossing" }, retirement: "unknown", failure: lateHomeFailure,
  });
  const refused = await check((e) => {
    assert.ok(e.storeBefore.observer && e.storeBefore.observer !== e.nativeCleanup.after.observer);
    e.nativeCleanup.after.observer = e.storeBefore.observer;
    e.cleanup.nativePageScope = structuredClone(e.nativeCleanup);
  });
  assert.equal(refused.selectedComplete, false);
  assert.equal(selected(refused)?.disposition, "proof-missing");
  assert.equal(selected(refused)?.qualificationPassed, false);
});

test("sealed Chromium late Home is a complete selected failure only with the exact tail", { timeout: 1200000 }, async (t) => {
  const { check, selected, profile } = await sealedLandingFailure(t, {
    app: "react-router", scenario: { lateLanding: true, afterCutoff: "crossing" }, retirement: "unknown", failure: lateHomeFailure,
  });
  for (const [name, change, invalid = []] of [
    ["unobserved child execution context", (e) => {
      const contexts = e.lateHomeTail.census.observedContexts;
      const context = 1 + Math.max(...contexts.map((r) => r.context));
      contexts.push({ context, uniqueId: "unobserved-child-context", frame: "unobserved-child-frame", default: true });
    }],
    ["post-seal frame swap", (e) => { lateHomeTeardownDetach(e, "swap"); }],
    ["unmarked", (e) => { delete e.lateHomeTail; }],
    ["wrong target census", (e) => { e.lateHomeTail.census.targets.find((r) => r.target === e.platformLifecycle.target.target).context = "unrelated"; }],
    ["missing census", (e) => { delete e.lateHomeTail.census; }],
    ["drifting native clock", (e) => { e.lateHomeTail.clock.at += 1; }],
    ["missing native body", (e) => {
      const body = e.harnessClosedLifecycle.events.findIndex((r, i) => i >= e.platformLifecycle.events.length && r.event === "native-response-body");
      assert.ok(body >= 0);
      e.harnessClosedLifecycle.events.splice(body, 1); e.lateHomeTail.eventCount--;
    }],
    ["first live landing ownership unknown", (e) => {
      e.nativeCleanup.after.unsupported.push("Unknown independent resource");
      e.cleanup.nativePageScope = structuredClone(e.nativeCleanup);
    }],
    ["original terminal ownership unknown", (e) => { e.nativeCleanup.terminalResources.unattributed.listeners++; }],
    ["changed earlier registration", (e) => { e.steps[0].resources.unattributedDetails[0].documentTarget[0] += 1000; }],
    ["missing native Home dispatch marker", (e) => {
      const marked = (event) => event.event === "Network.requestWillBeSent" && event.type === "Document"
        && event.path === "/" && event.replacementHome === true;
      const dispatch = e.platformLifecycle.events.find(marked);
      const closed = e.harnessClosedLifecycle.events.find(marked);
      assert.ok(dispatch && closed && dispatch.request === closed.request);
      delete dispatch.replacementHome;
      delete closed.replacementHome;
      const tail = replayLateHomeTail(e, settings.maxCleanupMs);
      assert.ok(tail.network, tail.reason);
      assert.equal(replayJSReplacement(e, profile, settings, { lateHome: tail }).reason, "Exact Marketplace cleanup landing not observed");
    }, ["Stored retirement proofs differ from native receipts"]],
  ]) await t.test(name, async () => {
    const refused = await check(change);
    assert.deepEqual(refused.invalid, invalid, refused.invalid.join("; "));
    assert.equal(refused.selectedComplete, false);
    assert.equal(refused.qualificationPassed, false);
    if (invalid.length) assert.equal(refused.status, "invalid");
    else {
      assert.equal(selected(refused)?.disposition, "proof-missing");
      assert.equal(selected(refused)?.qualificationPassed, false);
    }
  });
});

function failedRaw(summary, profile = plan.cases.find((p) => p.source === "api"), app = "nuxt") {
  const cell = summary.cells[app].find((c) => c.case === profile.key);
  Object.assign(cell, { outcome: "failed", reason: "Native apparatus deliberately unavailable", qualificationPassed: false, evidence: {
    environment: { ...structuredClone(settings.profiles[profile.device]), js: profile.js }, architecture: null, clock: { origin: "node.performance.now", startedAt: 0 }, steps: [],
    failures: ["Native apparatus deliberately unavailable"], gaps: ["No native observations"], functionalChecksPassed: false, domChecksPassed: false, nativeCleanup: null,
  } });
  return { cell, e: cell.evidence, profile };
}

test("sealed v2 cell replay distinguishes complete nonzero same-realm cleanup from missing evidence", { timeout: 90000 }, async (t) => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  await documentFixture({ ...profile, fixtureMeasuredFinalCleanup: true }, async (cell, app) => {
    const e = cell.evidence, c = e.nativeCleanup;
    assert.equal(cell.outcome, "failed");
    assert.equal(e.functionalChecksPassed, true, e.failures.join("; "));
    assert.equal(e.domChecksPassed, true);
    assert.equal(c.retired.owned.listeners, 1);
    assert.equal(c.probe.afterResources.listeners, 1);
    assert.deepEqual(c.probe.dispatched, ["invalid"]);
    assert.equal(c.before.realm, c.after.realm);
    assert.equal(e.architecture, "corten");
    const filterIndex = e.steps.findIndex((row) => row.action.kind === "filter");
    const filter = e.steps[filterIndex];
    assert.equal(filter.resources.realm, e.steps[filterIndex - 1].resources.realm);
    assert.equal(filter.retired.connected, false);
    assert.equal(filter.retired.owned.listeners, 0);
    assert.ok(e.steps.some((row) => row.platformRetirement) && e.jsDocumentNavigationProof.outcome === "unknown");
    const { f, projected } = savedDocumentFixture(t, cell, app, profile);
    assert.equal(projected.outcome, "failed");
    const index = plan.cases.indexOf(profile);
    const sealed = (owner, raw) => {
      const folder = mkdtempSync(join(tmpdir(), "browser-cleanup-record-"));
      owner.after(() => rmSync(folder, { recursive: true, force: true }));
      const store = new EvidenceStore(folder), summary = { ...f.summary, schema: recordSchema, cells: structuredClone(f.summary.cells) };
      const saved = summary.cells[app][index] = retainCell(store, app, index, raw);
      const manifest = store.seal(), reader = openEvidence(folder);
      const unpacked = cellReader(summary, reader)(saved, app);
      assert.deepEqual(reader.finish(), manifest);
      return { summary, unpacked };
    };
    const read = (owner, raw, { readbacks = true, allowObservedCleanupFailure = true, v2 = true, domObservers = new Set() } = {}) => {
      const { summary, unpacked } = sealed(owner, raw), journal = unpacked.evidence.platformLifecycle;
      const workers = replayWorkerAbsence(journal), peer = replayPeerApplicability(journal, workers);
      assert.deepEqual(unpacked.evidence.nativeCleanup?.retired?.owned, raw.evidence.nativeCleanup?.retired?.owned);
      const proof = v2 ? { readbacks, allowObservedCleanupFailure, domObservers, lifetimes: new Map([[app + "/" + profile.key, { workers, peer }]]) } : null;
      const blocked = [], derived = replayCell(unpacked, profile, app, summary, records, (r) => blocked.push(r), new Map(), proof);
      return nativeAttemptCells([{ app, case: profile.key, outcome: unpacked.outcome, blocked, derived }], summary)[0];
    };
    const result = read(t, cell);
    assert.deepEqual(result.blocked, []);
    assert.equal(result.disposition, "observed-target-failure");
    assert.equal(result.attemptComplete, true);
    assert.equal(result.qualificationPassed, false);

    const extraDetached = (sample) => {
      const { owned } = sample.scopes.find((row) => row.scope === sample.scope);
      sample.scopes.push({ scope: sample.realm + ":9999", connected: false, owned: { ...owned, timers: 1 } });
    };
    for (const [name, change, why, options] of [
      ["no retired DOM", (e) => delete e.nativeCleanup.dom, /cleanup proof unavailable/],
      ["no retirement probe", (e) => {
        delete e.nativeCleanup.probe;
        e.requestReconciliation = reconcileRequests(e, null, e.jsDocumentNavigationProof);
      }, /cleanup proof unavailable/],
      ["missing resource-count receipt", (e) => delete e.nativeCleanup.probe.afterResources, /cleanup proof unavailable/],
      ["count does not reconcile through the probe", (e) => { e.nativeCleanup.probe.afterResources.listeners = 0; }, /cleanup proof unavailable/],
      ["probe runtime error", (e) => e.nativeCleanup.probe.errors.push("synthetic gap"), /cleanup proof unavailable/],
      ["observer gap", (e) => e.gaps.push("synthetic observer gap"), /retains failures or evidence gaps/],
      ["earlier unattributed timer hidden by saved flags", (e) => {
        e.steps[0].resources.unattributed.timers = 1;
      }, /earlier native resource failure/],
      ["earlier same-realm retired listener hidden by saved flags", (e) => {
        const filter = e.steps.find((row) => row.action.kind === "filter");
        filter.retired.owned = { ...filter.retired.owned, listeners: 1 };
        filter.resources.scopes.find((row) => row.scope === filter.retired.scope).owned = { ...filter.retired.owned };
      }, /earlier native resource failure/],
      ["earlier action DOM inventory hides another detached scope", (e) => extraDetached(e.steps[0].resourcesAtDOM), /earlier native resource failure/],
      ["earlier action resource inventory hides another detached scope", (e) => extraDetached(e.steps[0].resources), /earlier native resource failure/],
      ...["before", "after", "released"].map((key) => [
        `cleanup ${key} inventory hides another detached scope`,
        (e) => extraDetached(e.nativeCleanup[key]), /cleanup proof unavailable/,
      ]),
      ["missing earlier replacement claim", (e) => delete e.jsDocumentNavigationProof, /JS document replacement proof unavailable/],
      ["unassigned request", (e) => {
        e.requestLedger.push({ ...e.requestLedger[0], id: "unassigned-during-cleanup" });
        e.jsDocumentNavigationProof = replayJSReplacement(e, profile, settings);
        e.requestReconciliation = reconcileRequests(e, null, e.jsDocumentNavigationProof);
      }, /Final request coverage unknown/],
      ["missing upstream reconciliation", (e) => delete e.upstreamReconciliation, /Final upstream reconciliation not retained/],
      ["missing independent readback", () => {}, /Independent readback endpoint.context.source binding/, { readbacks: false }],
      ["failed v2 preflight", () => {}, /cleanup proof unavailable/, { allowObservedCleanupFailure: false }],
      ["legacy replay", () => {}, /cleanup proof unavailable/, { v2: false }],
    ]) await t.test(name, (t) => {
      const raw = structuredClone(cell);
      change(raw.evidence);
      raw.evidence.cleanup.nativePageScope = structuredClone(raw.evidence.nativeCleanup);
      const result = read(t, raw, options);
      assert.ok(result.blocked.some((r) => why.test(r)), JSON.stringify({ disposition: result.disposition, attemptComplete: result.attemptComplete, blocked: result.blocked }));
      assert.equal(result.attemptComplete, false);
      assert.equal(result.qualificationPassed, false);
      assert.notEqual(result.disposition, "observed-target-failure");
    });
    for (const [name, change, why] of [
      ["cleanup probe reuses the first action DOM observer", (e) => { e.nativeCleanup.probe.observer = e.steps[0].dom.observer; }, /Reused native cleanup observer/],
      ["cleanup DOM reuses an independent read observer", (e) => { e.nativeCleanup.dom.observer = e.storeBefore.observer; }, /Reused native cleanup observer/],
      ["foreign probe identity", (e) => { e.nativeCleanup.probe.scope = "different-root"; }, /DOM\/probe identity differs/],
      ["erased retired count", (e) => { e.nativeCleanup.retired.owned = { ...e.nativeCleanup.retired.owned, listeners: 0 }; }, /retirement differs from raw ledger/],
      ["torn cleanup sidecar", (e) => { e.cleanup.nativePageScope = null; }, /cleanup sidecars differ/],
    ]) await t.test(name, (t) => {
      const raw = structuredClone(cell);
      raw.evidence.cleanup.nativePageScope = raw.evidence.nativeCleanup;
      change(raw.evidence);
      assert.throws(() => read(t, raw), why);
    });
    await t.test("cleanup shares the v2 observer inventory across cells", (t) => {
      const domObservers = new Set();
      assert.equal(read(t, cell, { domObservers }).attemptComplete, true);
      assert.throws(() => read(t, cell, { domObservers }), /Reused native cleanup observer/);
    });
    await t.test("a real late GET cannot be reassigned to the probe", async (t) => {
      await documentFixture({ ...profile, fixtureMeasuredFinalCleanup: true }, async (raw) => {
        const e = raw.evidence, c = e.nativeCleanup;
        e.provenance = cell.evidence.provenance;
        const native = reconcileNativeNetwork(e, false);
        assert.equal(native.outcome, "reconciled", native.reasons.join("; "));
        assert.ok(native.requests.find((r) => r.dispatch.path === "/late-cleanup").dispatch.receivedAt > c.probe.afterAt);
        assert.equal(read(t, raw).attemptComplete, false);

        c.probe.requests.push(e.requestLedger.find((r) => r.path === "/late-cleanup"));
        e.cleanup.nativePageScope = c;
        e.gaps = e.gaps.filter((gap) => !e.requestReconciliation.reasons.includes(gap));
        e.requestReconciliation = reconcileRequests(e, null, e.jsDocumentNavigationProof);
        assert.equal(e.requestReconciliation.outcome, "reconciled");
        const replayed = read(t, raw);
        assert.ok(replayed.blocked.includes("Native closed-scope DOM/probe cleanup proof unavailable"));
        assert.equal(replayed.attemptComplete, false);
      }, { app, lateDetached: true });
    });
    await t.test("a successful native POST inside the detached event probe prevents completeness", async (t) => {
      await documentFixture({ ...profile, fixtureMeasuredFinalCleanup: true, fixtureProbePost: true }, async (raw) => {
        const e = raw.evidence, c = e.nativeCleanup;
        e.provenance = cell.evidence.provenance;
        const network = reconcileNativeNetwork(e, false);
        assert.equal(network.outcome, "reconciled", network.reasons.join("; "));
        const post = network.requests.find((r) => r.dispatch.path === "/probe-post");
        assert.equal(post?.dispatch.method, "POST");
        assert.equal(post.response.status, 200);
        assert.ok(c.probe.at <= post.dispatch.receivedAt && post.body.receivedAt <= c.probe.afterAt);
        assert.deepEqual(c.probe.owned, c.probe.afterResources);
        assert.equal(c.probe.beforeSha256, c.probe.afterSha256);
        assert.deepEqual(c.probe.requests.map(({ path }) => path), ["/probe-post"]);
        for (const reassign of [false, true]) {
          if (reassign) {
            c.requests.push(c.probe.requests.pop());
            e.cleanup.nativePageScope = c;
            e.requestReconciliation = reconcileRequests(e, null, e.jsDocumentNavigationProof);
            assert.equal(e.requestReconciliation.outcome, "reconciled");
          }
          const result = read(t, raw);
          assert.equal(result.attemptComplete, false, JSON.stringify({ reassign, disposition: result.disposition, blocked: result.blocked }));
          assert.ok(result.blocked.includes("Native closed-scope DOM/probe cleanup proof unavailable"),
            JSON.stringify({ reassign, disposition: result.disposition, blocked: result.blocked, gaps: e.gaps }));
        }
      }, { app });
    });
    for (const method of ["POST", "GET"]) await t.test(`same-realm cleanup landing with a native ${method}`, async (t) => {
      await documentFixture({ ...profile, fixtureMeasuredFinalCleanup: true, fixtureLandingMethod: method }, async (raw) => {
        const e = raw.evidence, c = e.nativeCleanup;
        e.provenance = cell.evidence.provenance;
        const network = reconcileNativeNetwork(e, false);
        assert.equal(network.outcome, "reconciled", network.reasons.join("; "));
        const request = network.requests.find((r) => r.dispatch.path === "/probe-post");
        assert.equal(request?.dispatch.method, method);
        assert.equal(request.dispatch.sameDocumentOrigin, true);
        assert.equal(request.response.status, 200);
        assert.ok(c.navigation.at <= request.dispatch.receivedAt && request.body.receivedAt <= c.released.at);
        assert.deepEqual(c.requests.map((r) => [r.path, r.method]), [["/probe-post", method]]);
        assert.deepEqual(c.probe.requests, []);
        assert.deepEqual(c.probe.owned, c.probe.afterResources);
        const result = read(t, raw);
        const detail = JSON.stringify({ disposition: result.disposition, attemptComplete: result.attemptComplete, blocked: result.blocked });
        if (method === "POST") {
          assert.equal(result.attemptComplete, false, detail);
          assert.ok(result.blocked.includes("Native closed-scope DOM/probe cleanup proof unavailable"), detail);
        } else {
          assert.equal(result.disposition, "observed-target-failure", detail);
          assert.equal(result.attemptComplete, true, detail);
        }
        assert.equal(result.qualificationPassed, false);
        if (method === "GET") await t.test("resealed cross-origin landing GET cannot complete cleanup", (t) => {
          const changed = structuredClone(raw), evidence = changed.evidence;
          const dispatches = [evidence.platformLifecycle, evidence.harnessClosedLifecycle].map((j) =>
            j.events.filter((r) => r.event === "Network.requestWillBeSent" && r.request === request.dispatch.request && r.at === request.dispatch.at));
          assert.deepEqual(dispatches.map((rows) => rows.map((r) => r.sameDocumentOrigin)), [[true], [true]]);
          for (const [dispatch] of dispatches) dispatch.sameDocumentOrigin = false;
          evidence.platformRetirementProofs = evidence.steps.filter((row) => row.platformRetirement).map((row) => ({ action: row.action.id,
            proof: validatePlatformRetirement(evidence.platformLifecycle, { ...row.platformRetirement, observationMs: settings.observationMs }) }));
          evidence.jsDocumentNavigationProof = replayJSReplacement(evidence, profile, settings);
          evidence.requestReconciliation = reconcileRequests(evidence, null, evidence.jsDocumentNavigationProof);
          assert.equal(evidence.requestReconciliation.outcome, "reconciled");
          const rebound = reconcileNativeNetwork(evidence, false);
          assert.equal(rebound.outcome, "reconciled", rebound.reasons.join("; "));
          assert.equal(rebound.requests.find((r) => r.dispatch.request === request.dispatch.request).dispatch.sameDocumentOrigin, false);
          const replayed = read(t, changed);
          assert.equal(replayed.attemptComplete, false, JSON.stringify({ disposition: replayed.disposition, blocked: replayed.blocked }));
          assert.equal(replayed.disposition, "proof-missing");
          assert.ok(replayed.blocked.includes("Native closed-scope DOM/probe cleanup proof unavailable"));
        });
      }, { app });
    });
  }, { app: "corten" });
});

test("native binding-clock journal survives saved validation as an honest incomplete diagnostic", { timeout: 60000 }, async (t) => {
  const summary = unavailable(), { e, profile } = failedRaw(summary, plan.cases.find((p) => p.js && p.source === "fixture"), "nextjs");
  summary.options.apps = ["nextjs"];
  e.clock.startedAt = performance.now(); e.bindingInstance = randomUUID();
  const server = createServer((req, res) => { res.setHeader("content-type", "text/html"); res.end('<article class="marketplace"><section class="marketplace__alert"><form></form></section></article>'); });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  const browser = await chromium.launch({ headless: true }); let lifecycle;
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    const page = await context.newPage(), cdp = await context.newCDPSession(page);
    lifecycle = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: true });
    await lifecycle.enable(); await lifecycle.enableDomains(); await lifecycle.startObservation();
    await page.goto("about:blank");
    await page.setContent('<article class="marketplace"><section class="marketplace__alert"><form></form></section></article>');
    const resources = new ResourceAudit(page, cdp, true, lifecycle);
    e.resourceBaseline = await resources.checkpoint(); lifecycle.markApplicationStart();
    const row = { action: structuredClone(profile.steps[0]), at: performance.now() - e.clock.startedAt,
      timing: { dispatchMs: 0, visibleChangeObservedMs: 0, settledObservedMs: 0 }, requests: [], document: null,
      domPassed: false, failures: ["Only native clock observations collected; no marketplace semantic proof"], lifecycleFailures: [], errors: [] };
    e.steps.push(row);
    row.bindingWindow = await beginBindingWindow(cdp, lifecycle, resources, { instance: e.bindingInstance, case: profile.key, action: row.action.id });
    await finishBindingWindow(lifecycle, row.bindingWindow, null);
    row.dispatchStartedAt = performance.now();
    await page.goto(`http://127.0.0.1:${server.address().port}${row.action.path}`);
    row.resourcesAtDOM = await resources.checkpoint();
    row.dom = { observer: randomUUID(), scope: row.resourcesAtDOM.scope, url: { path: row.action.path }, page: null, native: {} };
    await lifecycle.finishObservation({ observationMs: 0 }); e.platformLifecycle = lifecycle.snapshot();
    e.requestLedgerEndedAt = performance.now();
    await context.close(); e.cleanup = { contextClosed: !browser.contexts().includes(context), nativePageScope: null };
    e.harnessClosedLifecycle = lifecycle.snapshot();
    const f = fixture(t, summary), baseline = f.check();
    assert.deepEqual(baseline.invalid, [], baseline.invalid.join("; ")); assert.equal(baseline.outcome, "blocked");
    assert.equal(baseline.qualificationPassed, false); assert.equal(baseline.readyForLoad, false);
    assert.ok(baseline.blocked.length, "Native/source/response/peer limitations remain blocked, not erased");
    const original = structuredClone(e);
    for (const [name, mutate] of [
      ["binding pair at terminal native time", (e) => {
        const at = e.platformLifecycle.events.find((r) => r.phase === "terminal-native-clock").at;
        for (const j of [e.platformLifecycle, e.harnessClosedLifecycle]) j.events.filter((r) => r.phase?.startsWith("binding-")).forEach((r) => { r.at = at; });
      }],
      ["binding pair at initial native time", (e) => {
        const at = e.platformLifecycle.events.find((r) => r.phase === "initial-native-clock").at;
        for (const j of [e.platformLifecycle, e.harnessClosedLifecycle]) j.events.filter((r) => r.phase?.startsWith("binding-")).forEach((r) => { r.at = at; });
      }],
      ["unbound clock", (e) => { e.platformLifecycle.events.find((r) => r.phase?.startsWith("binding-")).phase = "binding-other-before-native-clock"; }],
      ["misbound action", (e) => { e.steps[0].bindingWindow.action = "other"; }],
      ["future sample", (e) => { e.platformLifecycle.events.find((r) => r.phase?.startsWith("binding-")).at += 3600; }],
    ]) await t.test(name, () => {
      Object.keys(e).forEach((k) => delete e[k]); Object.assign(e, structuredClone(original)); mutate(e); f.save();
      assert.equal(f.check().outcome, "invalid", name);
    });
  } finally {
    try { if (lifecycle) await lifecycle.close(); }
    finally { await browser.close(); server.closeAllConnections(); await new Promise((r) => server.close(r)); }
  }
});

test("standalone saved validator retains all 240 unavailable cells, remains blocked and writes nothing", (t) => {
  const f = fixture(t), before = treeHashes(f.folder), result = f.check();
  assert.equal(result.outcome, "blocked", result.invalid.join("; ")); assert.deepEqual(result.invalid, []);
  assert.deepEqual(result.inventory, { candidates: 10, profiles: 24, cells: 240, captureFiles: 10 });
  assert.equal(result.qualificationPassed, false); assert.equal(result.readyForLoad, false);
  assert.match(result.blocked.join("; "), /isolation.*closed-peer.*worker/);
  assert.deepEqual(treeHashes(f.folder), before);
  for (const input of [undefined, null, [], "folder", {}, { folder: f.folder, round: "w1", commit, waiver: true }]) {
    assert.equal(validateSaved(input).outcome, "invalid", "malformed API options return invalid, not an exception or ignored option");
  }
});

test("strict CLI is cwd-independent, offline, and distinguishes blocked from invalid exit codes", (t) => {
  const f = fixture(t), elsewhere = dirname(repo), folder = relative(repo, f.folder);
  // An absolute local folder is relocatable; a repo-relative folder with traversal is not.
  assert.equal(validateSaved({ folder, round: "w1", commit }).outcome, "invalid");
  const invoke = (extra = []) => spawnSync(process.execPath, [script, "--folder", f.folder, "--round", "w1", "--commit", commit, ...extra], {
    cwd: elsewhere, encoding: "utf8", windowsHide: true, env: { ...process.env, GIT_DIR: "nonexistent-hostile-git-dir", GIT_WORK_TREE: "nonexistent-hostile-tree",
      GIT_CONFIG_COUNT: "1", GIT_CONFIG_KEY_0: "remote.origin.url", GIT_CONFIG_VALUE_0: "https://must-not-be-contacted.invalid",
      PATH: process.platform === "win32" ? join(process.env.SystemRoot, "System32/WindowsPowerShell/v1.0") : "" }, timeout: 60000,
  });
  const child = invoke(); assert.equal(child.status, 1, child.stderr); assert.equal(JSON.parse(child.stdout).outcome, "blocked");
  const duplicate = invoke(["--round", "w1"]); assert.equal(duplicate.status, 2);
  const invalid = spawnSync(process.execPath, [script, "--folder", f.folder, "--round", "r1", "--commit", commit], { cwd: elsewhere, encoding: "utf8", windowsHide: true, timeout: 30000 });
  assert.equal(invalid.status, 2); assert.equal(JSON.parse(invalid.stdout).outcome, "invalid");
});

test("current inventory, options, raw hashes, provenance, summaries and retained families cannot be substituted", async (t) => {
  const mutations = [
    ["extra candidate", (s) => { s.cells.unknown = s.cells.nuxt; }],
    ["missing candidate", (s) => { delete s.cells.nuxt; }],
    ["missing profile", (s) => { s.cells.nuxt.pop(); }],
    ["extra profile", (s) => { s.cells.nuxt.push(s.cells.nuxt[0]); }],
    ["duplicate profile", (s) => { s.cells.nuxt[1] = s.cells.nuxt[0]; }],
    ["changed plan", (s) => { s.effectivePlan.cases.pop(); }],
    ["changed setting", (s) => { s.settings.observationMs = 0; }],
    ["unknown option", (s) => { s.options.waiver = true; }],
    ["wrong round", (s) => { s.options.round = "w2"; }],
    ["dirty contradiction", (s) => { s.code.dirty = true; }],
    ["wrong commit", (s) => { s.code.commit = "b".repeat(40); }],
    ["malformed runner source", (s) => { s.code.runnerFiles['lifecycle.mjs'] = "not-a-hash"; }],
    ["runner extra", (s) => { s.code.runnerFiles['missing.mjs'] = "0".repeat(64); }],
    ["fixture hash", (s) => { s.fixtureSha256 = "0".repeat(64); }],
    ["clean diff hash", (s) => { s.code.runnerDiffSha256 = "0".repeat(64); }],
    ["retained family", (s) => { s.retainedFamilies.pop(); }],
    ["group promotion", (s) => { s.qualificationPassed = true; }],
    ["readiness promotion", (s) => { s.readyForLoad = true; }],
    ["cell promotion", (s) => { s.cells.nuxt[0].qualificationPassed = true; }],
    ["unsupported without raw", (s) => { s.cells.nuxt[0].outcome = "unsupported"; }],
    ["capture path traversal", (s) => { s.strictCaptureExport.manifest = "../manifest.json"; }],
  ];
  const f = fixture(t), original = structuredClone(f.summary);
  for (const [name, mutate] of mutations) await t.test(name, () => {
    Object.keys(f.summary).forEach((k) => delete f.summary[k]); Object.assign(f.summary, structuredClone(original)); mutate(f.summary); f.save(false);
    assert.equal(f.check().outcome, "invalid", name);
  });
});

test("missing/extra receipts, malformed JSON, capture and manifest tampering are invalid", async (t) => {
  const f = fixture(t);
  const probes = [
    ["missing capture", () => unlinkSync(join(f.folder, "captures/nuxt.json"))],
    ["missing manifest", () => unlinkSync(join(f.folder, "captures/manifest.json"))],
    ["missing raw summary", () => unlinkSync(join(f.folder, "summary.json"))],
    ["extra app capture", () => pretty(join(f.folder, "captures/unknown.json"), {})],
    ["extra directory", () => mkdirSync(join(f.folder, "extra"))],
    ["non-file receipt", () => { unlinkSync(join(f.folder, "captures/nuxt.json")); mkdirSync(join(f.folder, "captures/nuxt.json")); }],
    ["duplicate JSON key", () => writeFileSync(join(f.folder, "summary.json"), '{"schema":"x","schema":"native-fullstack-browser/v1"}')],
    ["malformed JSON", () => writeFileSync(join(f.folder, "summary.json"), "{")],
    ["capture derived tamper", () => { const p = join(f.folder, "captures/nuxt.json"), v = JSON.parse(readFileSync(p)); v.cases[0].reason = "changed"; pretty(p, v); }],
    ["manifest hash tamper", () => { const p = join(f.folder, "captures/manifest.json"), v = JSON.parse(readFileSync(p)); v.reports.nuxt.captureSha256 = "0".repeat(64); pretty(p, v); }],
    ["fixture bytes", () => writeFileSync(join(f.folder, "marketplace.json"), "{}")],
  ];
  for (const [name, mutate] of probes) await t.test(name, () => {
    f.save(); writeFileSync(join(f.folder, "marketplace.json"), JSON.stringify(records)); mutate();
    assert.equal(f.check().outcome, "invalid", name);
    if (existsSync(join(f.folder, "captures/unknown.json"))) unlinkSync(join(f.folder, "captures/unknown.json"));
    if (lstatSync(join(f.folder, "captures/nuxt.json"), { throwIfNoEntry: false })?.isDirectory()) rmdirSync(join(f.folder, "captures/nuxt.json"));
    if (existsSync(join(f.folder, "extra"))) rmdirSync(join(f.folder, "extra"));
  });
});

test("path traversal, network/device/ADS paths and linked evidence cannot be read as saved proof", async (t) => {
  const f = fixture(t);
  for (const path of ["../outside", "work/../../outside", "\\\\server\\share", "//server/share", "\\\\?\\C:\\evidence", "https://example.invalid", "C:relative", f.folder + ":stream", f.folder + "/tail. ", f.folder + "/NUL"]) {
    assert.equal(validateSaved({ folder: path, round: "w1", commit }).outcome, "invalid", path);
  }
  const target = join(f.folder, "summary.json"), backup = f.folder + "-summary.json";
  renameSync(target, backup); linkSync(backup, target);
  try { assert.equal(f.check().outcome, "invalid", "hard links forbidden even with correct content and exact file inventory"); }
  finally { unlinkSync(target); renameSync(backup, target); }
  const alias = join(f.folder, "alias");
  symlinkSync(join(f.folder, "captures"), alias, process.platform === "win32" ? "junction" : "dir");
  assert.equal(f.check().outcome, "invalid", "junction/reparse subtree forbidden");
  assert.equal(validateSaved({ folder: alias, round: "w1", commit }).outcome, "invalid", "linked root forbidden"); unlinkSync(alias);
  const nested = join(f.folder, "captures", "nested-link");
  symlinkSync(dirname(f.folder), nested, process.platform === "win32" ? "junction" : "dir");
  try {
    const result = f.check();
    assert.equal(result.outcome, "invalid", "linked descendant cannot be enumerated");
    if (process.platform === "win32") assert.deepEqual(result.invalid, ["Reparse evidence path forbidden"]);
  }
  finally { unlinkSync(nested); }
  if (process.platform === "win32") await t.test("Windows attribute scan refuses a file reparse point", (t) => {
    const fileLink = join(f.folder, "captures", "linked-file.json");
    try { symlinkSync(target, fileLink, "file"); }
    catch (error) {
      if (["EPERM", "EACCES"].includes(error.code)) return t.skip("Windows file symlinks need Developer Mode or elevated permission");
      throw error;
    }
    try {
      const result = f.check();
      assert.equal(result.outcome, "invalid");
      assert.deepEqual(result.invalid, ["Reparse evidence path forbidden"]);
    } finally { unlinkSync(fileLink); }
  });
  const rootLink = f.folder + "-link";
  symlinkSync(dirname(f.folder), rootLink, process.platform === "win32" ? "junction" : "dir");
  try { assert.equal(validateSaved({ folder: join(rootLink, basename(f.folder)), round: "w1", commit }).outcome, "invalid", "linked ancestor of an otherwise valid full inventory forbidden"); }
  finally { unlinkSync(rootLink); }
  symlinkSync(f.folder, rootLink, process.platform === "win32" ? "junction" : "dir");
  try { assert.equal(validateSaved({ folder: rootLink, round: "w1", commit }).outcome, "invalid", "linked root with otherwise valid full inventory forbidden"); }
  finally { unlinkSync(rootLink); }
});

test("missing native proof is blocked; invented zero workers, cleanup, or final reconciliation cannot promote it", (t) => {
  const summary = unavailable(), { e } = failedRaw(summary), f = fixture(t, summary);
  let r = f.check(); assert.equal(r.outcome, "blocked", r.invalid.join("; "));
  assert.match(r.cells.find((c) => c.derived)?.blocked.join("; "), /Final raw browser request ledger unavailable.*Final upstream ledger unavailable.*lifecycle journal unavailable/);
  e.requestReconciliation = { outcome: "reconciled", reasons: [], assignments: [] }; f.save();
  assert.equal(f.check().outcome, "invalid"); delete e.requestReconciliation;
  e.platformLifecycle = { schema: "native-browser-platform-lifetimes/v2", events: [], realms: [], contextConfiguration: { javaScriptEnabled: true }, coverage: { workerNetwork: true, sharedWorkerOwnership: true, serverSocketPeerClosure: true } };
  f.save(); r = f.check(); assert.equal(r.outcome, "blocked", r.invalid.join("; ")); assert.equal(r.qualificationPassed, false);
});

test("well-formed but unauthenticated source hashes and dirty execution stay blocked without network access", (t) => {
  const f = fixture(t), originalFetch = globalThis.fetch;
  globalThis.fetch = () => { throw new Error("Saved validation must not access the network"); };
  try {
    f.summary.code.runnerFiles['lifecycle.mjs'] = "0".repeat(64); f.save();
    let result = f.check(); assert.equal(result.outcome, "blocked", result.invalid.join("; "));
    assert.match(result.blocked.join("; "), /runner hashes differ/);
    f.summary.code.dirty = true; f.summary.code.status = " M bench/fullstack-browser/lifecycle.mjs"; f.save();
    result = f.check(); assert.equal(result.outcome, "blocked", result.invalid.join("; "));
    assert.match(result.blocked.join("; "), /Dirty producer/);
  } finally { globalThis.fetch = originalFetch; }
});

test("coherently reprojected SSR/timing contradictions are invalid, absent receipts stay blocked", async (t) => {
  const summary = unavailable(), { cell, e, profile } = failedRaw(summary);
  // Deliberately failed synthetic metadata, not browser execution or a qualification fixture.
  const request = { id: "synthetic-document", method: "GET", path: profile.steps[0].path, query: {}, resource: "document", transport: "document",
    completed: true, status: 200, failure: null, hasCsp: false, input: null, components: [], bodySha256: sha256("synthetic failed-only body"),
    bytes: { encodedBody: 26, headers: 0, decodedBody: 26 } };
  e.steps = [{ action: structuredClone(profile.steps[0]), at: 10, requests: [request], dom: null, domPassed: false,
    document: { observer: "synthetic-parser", scope: "synthetic-parser-scope", url: { path: request.path, query: {} }, status: 200, responseSha256: request.bodySha256, page: null, native: {} },
    timing: { dispatchMs: 2, visibleChangeObservedMs: 3, settledObservedMs: 4 }, retired: null,
    failures: ["No native page observed"], lifecycleFailures: [], errors: [] }];
  e.readiness = { definition: "Synthetic failed-only apparatus metadata", actionableObservedMs: 5 };
  e.requestLedgerEndedAt = 20;
  const f = fixture(t, summary), original = structuredClone(e), baseline = f.check();
  assert.equal(baseline.outcome, "blocked", baseline.invalid.join("; "));
  const invalid = [
    ["malformed SSR hash", (e) => { e.steps[0].document.responseSha256 = true; }, /SSR response hash/],
    ["conflicting SSR hash", (e) => { e.steps[0].document.responseSha256 = "0".repeat(64); }, /SSR hash contradicts/],
    ["conflicting SSR status", (e) => { e.steps[0].document.status = 404; }, /SSR status contradicts/],
    ["conflicting SSR path", (e) => { e.steps[0].document.url.path = "/unrelated"; }, /SSR response URL contradicts/],
    ["conflicting SSR query", (e) => { e.steps[0].document.url.query = { sort: "price" }; }, /SSR response URL contradicts/],
    ["malformed SSR URL", (e) => { e.steps[0].document.url = false; }, /Malformed SSR response URL/],
    ["malformed SSR status", (e) => { e.steps[0].document.status = "200"; }, /Malformed SSR response status/],
    ["malformed SSR parser", (e) => { e.steps[0].document.observer = false; }, /SSR parser identity/],
    ["negative dispatch duration", (e) => { e.steps[0].timing.dispatchMs = -1; }, /action duration/],
    ["backwards visible duration", (e) => { e.steps[0].timing.visibleChangeObservedMs = 1; }, /action duration/],
    ["backwards settlement duration", (e) => { e.steps[0].timing.settledObservedMs = 2; }, /action duration/],
    ["boolean action duration", (e) => { e.steps[0].timing.dispatchMs = true; }, /action duration/],
    ["malformed timing shape", (e) => { e.steps[0].timing = false; }, /timing shape/],
    ["malformed readiness shape", (e) => { e.readiness = false; }, /readiness shape/],
    ["boolean readiness duration", (e) => { e.readiness.actionableObservedMs = true; }, /readiness duration/],
    ["negative readiness duration", (e) => { e.readiness.actionableObservedMs = -1; }, /readiness duration/],
    ["readiness before settlement", (e) => { e.readiness.actionableObservedMs = 3; }, /Readiness predates/],
    ["final boundary before action", (e) => { e.requestLedgerEndedAt = 0; }, /boundary predates/],
    ["final boundary before settlement", (e) => { delete e.readiness; e.requestLedgerEndedAt = 13; }, /boundary predates/],
    ["final boundary before readiness", (e) => { e.requestLedgerEndedAt = 14; }, /boundary predates/],
    ["overlapping subsequent action", (e) => { e.steps.push({ ...structuredClone(e.steps[0]), action: profile.steps[1], at: 13 }); }, /previous observation/],
  ];
  const missing = [
    ["missing SSR observation", (e) => { delete e.steps[0].document; }],
    ["missing SSR hash", (e) => { delete e.steps[0].document.responseSha256; }],
    ["missing SSR status", (e) => { delete e.steps[0].document.status; }],
    ["missing SSR URL", (e) => { delete e.steps[0].document.url; }],
    ["missing SSR query", (e) => { delete e.steps[0].document.url.query; }],
    ["missing SSR parser identity", (e) => { delete e.steps[0].document.observer; }],
    ["missing browser document", (e) => { e.steps[0].requests = []; }],
    ["ambiguous browser document", (e) => { e.steps[0].requests.push({ ...e.steps[0].requests[0], id: "second-synthetic-document" }); }],
    ["missing timing", (e) => { delete e.steps[0].timing; }],
    ["partial timing", (e) => { e.steps[0].timing.visibleChangeObservedMs = null; }],
    ["missing readiness", (e) => { delete e.readiness; }],
    ["partial readiness", (e) => { e.readiness.actionableObservedMs = null; }],
    ["missing final boundary", (e) => { delete e.requestLedgerEndedAt; }],
    ["null final boundary", (e) => { e.requestLedgerEndedAt = null; }],
  ];
  for (const [name, mutate, message] of [...invalid, ...missing]) await t.test(name, () => {
    cell.evidence = structuredClone(original); mutate(cell.evidence); f.save(); // Regenerate every projection and raw/capture hash.
    const result = f.check();
    assert.equal(result.outcome, message ? "invalid" : "blocked", `${name}: ${result.invalid.join("; ")}`);
    if (message) assert.match(result.invalid.join("; "), message);
    else assert.deepEqual(result.invalid, []);
    assert.equal(result.qualificationPassed, false); assert.equal(result.readyForLoad, false);
  });
});

test("partial failed receipt chronology and readbacks remain diagnostic, not fabricated qualification", async (t) => {
  const summary = unavailable(), { cell, e, profile } = failedRaw(summary), zero = Object.fromEntries(["subscriptions", "connections", "listeners", "timers", "pendingTasks"].map((k) => [k, 0]));
  const resource = (at, realm = "synthetic-live") => ({ observer: `synthetic-resource-${at}`, at, realm, scope: realm, scriptExecutionEnabled: profile.js, scopes: [], unsupported: [], unattributed: { ...zero } });
  const read = (id) => ({ observer: `synthetic-read-${id}`, outcome: "read", via: "independent-read", status: 200, path: "/api/alerts", alerts: [] });
  // Explicitly synthetic FAILED metadata, never a native run or positive qualification fixture.
  e.resourceBaseline = resource(2, "synthetic-blank"); e.storeBefore = read("initial");
  e.steps = [{ action: structuredClone(profile.steps[0]), at: 10, timing: { dispatchMs: 2, visibleChangeObservedMs: 3, settledObservedMs: 4 },
    requests: [], document: null, dom: { observer: "synthetic-dom", scope: "synthetic-live", url: { path: profile.steps[0].path }, page: null, native: {} },
    domPassed: false, resourcesAtDOM: resource(15), resources: resource(20), retired: null, failures: ["No native page executed"], lifecycleFailures: [], errors: [] }];
  e.readiness = { definition: "Synthetic failed-only metadata", actionableObservedMs: 5 };
  e.mutationProbes = { before: read("mutation"), otherContext: { before: read("other-before"), after: read("other-after") }, attempts: [{ readback: read("rejection") }], failures: ["No native mutation execution"] };
  e.nativeCleanup = { outcome: "failed", before: resource(50), navigation: { at: 55 }, after: resource(60), detachedAt: 61, released: resource(62),
    probe: { at: 65, afterAt: 70 }, platformProbe: { receivedAt: 71, finishedAt: 72 }, retired: null, failures: ["No native cleanup executed"] };
  e.cleanup = { contextClosed: false, error: "No browser executed", nativePageScope: structuredClone(e.nativeCleanup) };
  e.platformLifecycle = { schema: "native-browser-platform-lifetimes/v2", contextConfiguration: { javaScriptEnabled: profile.js }, coverage: {},
    target: { target: "synthetic-target", context: "synthetic-context", type: "page" }, boundaries: { startedAt: 1, applicationStartedAt: 3, terminalStartedAt: 80, endedAt: 100 },
    events: [{ event: "native-clock-sample", phase: "initial-native-clock", startedAt: 0.1, receivedAt: 0.2, at: 99999 },
      { event: "Runtime.executionContextCreated", uniqueId: "blank", receivedAt: 0.3 }, { event: "domain-enabled", receivedAt: 0.4 },
      { event: "Target.getTargets", phase: "initial", startedAt: 0.5, receivedAt: 0.6 },
      { event: "Runtime.executionContextCreated", uniqueId: "live", receivedAt: 12 },
      { event: "unique-context-read-probe", receivedAt: 90, finishedAt: 91 },
      { event: "Target.getTargets", phase: "terminal", startedAt: 95, receivedAt: 96 }],
    realms: [{ realm: "synthetic-blank", uniqueId: "blank", observedAt: 1.8 }, { realm: "synthetic-live", uniqueId: "live", observedAt: 14 }],
    documents: [{ observer: "synthetic-dom", realm: "synthetic-live", observedAt: 21, identityObservation: { startedAt: 22, finishedAt: 23 } },
      { observer: "synthetic-terminal", realm: "synthetic-live", observedAt: 75, identityObservation: { startedAt: 76, finishedAt: 77 } }], observationFailures: [] };
  e.harnessClosedLifecycle = structuredClone(e.platformLifecycle);
  e.harnessClosedLifecycle.events.push({ event: "Target.targetDestroyed", receivedAt: 105 });
  e.harnessClosedLifecycle.observationFailures.push({ phase: "page-session-closed", at: 106 });
  e.requestLedgerEndedAt = 102; // Post-harness receipts must NOT be charged to this native boundary.
  const f = fixture(t, summary), original = structuredClone(e), baseline = f.check();
  assert.equal(baseline.outcome, "blocked", baseline.invalid.join("; "));
  const invalid = [
    ["initial read HTTP failure labeled read", (e) => { e.storeBefore.status = 500; }, /HTTP status/],
    ["mutation read HTTP failure labeled read", (e) => { e.mutationProbes.before.status = 500; }, /HTTP status/],
    ["other session read HTTP failure labeled read", (e) => { e.mutationProbes.otherContext.after.status = 500; }, /HTTP status/],
    ["rejection read HTTP failure labeled read", (e) => { e.mutationProbes.attempts[0].readback.status = 500; }, /HTTP status/],
    ["read endpoint changed", (e) => { e.mutationProbes.before.path = "/other-store"; }, /endpoint changed/],
    ["read reused native form response", (e) => { e.storeBefore.path = e.steps[0].action.path; }, /separate native store/],
    ["read source conflicts", (e) => { e.storeBefore.source = profile.source === "api" ? "fixture" : "api"; }, /identity contradicts/],
    ["read round conflicts", (e) => { e.storeBefore.round = "w999"; }, /identity contradicts/],
    ["read case conflicts", (e) => { e.storeBefore.case = "unrelated-case"; }, /identity contradicts/],
    ["read observer reused", (e) => { e.storeBefore.observer = e.steps[0].dom.observer; }, /observer missing\/reused/],
    ["read malformed HTTP status", (e) => { e.storeBefore.status = true; }, /Malformed.*status/],
    ["read malformed contents", (e) => { e.storeBefore.alerts = { alerts: [] }; }, /Malformed.*contents/],
    ["resource baseline overlaps journey", (e) => { e.resourceBaseline.at = 11; }, /baseline\/action/],
    ["cleanup overlaps journey", (e) => { e.nativeCleanup.before.at = 19; }, /Journey\/cleanup/],
    ["pre-baseline receipt before case", (e) => { e.platformLifecycle.events[0].receivedAt = -1; }, /pre-case/],
    ["target request has backwards start", (e) => { e.platformLifecycle.events[3].startedAt = 0.7; }, /receipt.*order/],
    ["realm precedes its native context", (e) => { e.platformLifecycle.realms[1].observedAt = 11; }, /Context\/realm/],
    ["parser precedes dependent resource", (e) => { e.platformLifecycle.documents[0].observedAt = 19; }, /Action\/parser/],
    ["parser identity precedes parser", (e) => { e.platformLifecycle.documents[0].identityObservation.startedAt = 20; }, /Dependent parser/],
    ["parser identity outlives terminal", (e) => { e.platformLifecycle.documents[0].identityObservation.finishedAt = 101; }, /Dependent parser/],
    ["actual receipt outlives declared terminal", (e) => { e.platformLifecycle.events.at(-1).receivedAt = 103; }, /receipt\/terminal/],
    ["probe finish outlives terminal", (e) => { e.platformLifecycle.events[5].finishedAt = 103; }, /completion\/terminal/],
    ["post-cleanup parser precedes cleanup", (e) => { e.platformLifecycle.documents[1].observedAt = 59; }, /Post-cleanup parser/],
    ["post-cleanup parser precedes dependent probe", (e) => { e.platformLifecycle.documents[1].observedAt = 71; }, /Post-cleanup parser/],
    ["malformed harness close duration", (e) => { e.cleanup.closeMs = -1; }, /context-close duration/],
    ["native observer failure outlives boundary", (e) => { e.platformLifecycle.observationFailures.push({ at: 103 }); }, /failure\/terminal/],
    ["post-harness rewrites native prefix", (e) => { e.harnessClosedLifecycle.events[1].receivedAt = 0.31; }, /prefix/],
    ["upstream sample outlives browser boundary", (e) => { e.upstreamLedger = { phases: [], terminal: { startedAt: 104, finishedAt: 105 } }; }, /boundary predates/],
  ];
  const blocked = [
    ["genuine failed read HTTP 500", (e) => { Object.assign(e.storeBefore, { outcome: "failed", status: 500, alerts: null, reason: "Actual HTTP failure retained" }); }],
    ["missing read status", (e) => { delete e.storeBefore.status; }],
    ["missing read endpoint", (e) => { delete e.storeBefore.path; }],
    ["missing read observer", (e) => { delete e.storeBefore.observer; }],
    ["missing read contents", (e) => { delete e.storeBefore.alerts; }],
    ["missing read method", (e) => { delete e.storeBefore.via; }],
    ["missing parser identity", (e) => { delete e.platformLifecycle.documents[0].identityObservation; delete e.harnessClosedLifecycle.documents[0].identityObservation; }],
    ["missing target request start", (e) => { delete e.platformLifecycle.events[3].startedAt; delete e.harnessClosedLifecycle.events[3].startedAt; }],
  ];
  for (const [name, mutate, message] of [...invalid, ...blocked]) await t.test(name, () => {
    cell.evidence = structuredClone(original); mutate(cell.evidence); cell.evidence.cleanup.nativePageScope = structuredClone(cell.evidence.nativeCleanup); f.save();
    const result = f.check(); assert.equal(result.outcome, message ? "invalid" : "blocked", result.invalid.join("; "));
    if (message) assert.match(result.invalid.join("; "), message); else assert.deepEqual(result.invalid, []);
    assert.equal(result.qualificationPassed, false); assert.equal(result.readyForLoad, false);
  });
});

test("readback endpoint is fixed across profiles and honors the default target contract", (t) => {
  const summary = unavailable(), { e, profile } = failedRaw(summary);
  const read = (observer, path) => ({ observer, path, status: 200, outcome: "read", via: "independent-read", alerts: [] });
  e.storeBefore = read("synthetic-first-case", "/api/alerts");
  const second = failedRaw(summary, plan.cases.find((p) => p.source === profile.source && p.key !== profile.key));
  second.e.storeBefore = read("synthetic-second-case", "/other-native-store");
  const f = fixture(t, summary);
  assert.match(f.check().invalid.join("; "), /endpoint changed/);
  second.e.storeBefore = read("synthetic-second-case", "/api/alerts");
  summary.options.targets = null;
  summary.options.build = true;
  summary.targetsSha256 = sha256(JSON.stringify(Object.fromEntries(candidates.map((a) => [a, { image: `cb-marketplace-${a}`, readback: { path: "/api/alerts" } }]))));
  e.storeBefore.path = "/different-default-store"; f.save();
  assert.match(f.check().invalid.join("; "), /endpoint changed/);
});

test("actual HTTP upstream receipts are conserved through probes/cleanup/final, with hostile terminal mutations rejected", async (t) => {
  const summary = unavailable(), { e, profile } = failedRaw(summary), source = createUpstream({ item_1: { value: 1 } });
  source.listen(0, "127.0.0.1"); await once(source, "listening"); const base = `http://127.0.0.1:${source.address().port}`;
  const audit = new UpstreamAudit(async () => (await fetch(base + "/__browser/counters")).json());
  try {
    await audit.start();
    for (const phase of ["initial-store", ...profile.steps.map((s) => s.id), "mutation-probes", "cleanup"]) {
      const row = await audit.begin(phase);
      if (["mutation-probes", "cleanup"].includes(phase)) await (await fetch(base + "/marketplace/records/item_1")).arrayBuffer();
      await audit.end(row);
    }
    const terminalAt = audit.ledger.phases.at(-1).after.finishedAt + settings.observationMs;
    while (performance.now() < terminalAt)
      await new Promise((r) => setTimeout(r, terminalAt - performance.now()));
    await audit.finish();
  } finally { source.closeAllConnections(); await new Promise((r) => source.close(r)); }
  const options = { source: profile.source, actions: profile.steps.map((s) => s.id), observationMs: settings.observationMs };
  e.upstreamLedger = structuredClone(audit.ledger); e.upstreamReconciliation = reconcileUpstream(e.upstreamLedger, options);
  assert.equal(e.upstreamReconciliation.outcome, "reconciled"); const f = fixture(t, summary), original = structuredClone(e.upstreamLedger);
  assert.equal(f.check().outcome, "blocked");
  for (const [name, mutate] of [
    ["missing terminal", (l) => { l.terminal = null; }],
    ["missing mutation phase", (l) => { l.phases.splice(-2, 1); }],
    ["missing cleanup phase", (l) => { l.phases.pop(); }],
    ["truncated final receipts", (l) => { l.terminal.snapshot.events.pop(); }],
    ["replaced source", (l) => { l.terminal.snapshot.ledger = "different"; }],
    ["terminal failure conflict", (l) => { l.terminal.snapshot.events[0].cancelled = l.terminal.snapshot.events[0].started; }],
    ["pending cleanup request", (l) => { l.phases.at(-1).after.snapshot.events.at(-1).completed = null; l.terminal.snapshot.events.at(-1).completed = null; }],
    ["late unexplained request", (l) => { l.terminal.snapshot.events.push({ ...l.terminal.snapshot.events[0], request: "late" }); }],
  ]) await t.test(name, () => {
    e.upstreamLedger = structuredClone(original); mutate(e.upstreamLedger); f.save();
    const r = f.check(); assert.equal(r.outcome, "invalid", `${name}: ${JSON.stringify(r.invalid)}`);
  });
  e.upstreamLedger = structuredClone(original); e.upstreamLedger.terminal = null;
  e.upstreamReconciliation = reconcileUpstream(e.upstreamLedger, options); f.save();
  const missing = f.check(); assert.equal(missing.outcome, "blocked", missing.invalid.join("; "));
  assert.match(missing.cells.find((c) => c.derived).blocked.join("; "), /Final upstream coverage unknown/);
});

test("late failed POST and body capture errors survive full final-request rederivation", (t) => {
  const summary = unavailable(), { e } = failedRaw(summary), f = fixture(t, summary);
  e.requestLedger = []; e.networkFailures = []; e.runtimeErrors = [];
  e.requestReconciliation = reconcileRequests(e); f.save(); assert.equal(f.check().outcome, "blocked");
  e.requestLedger.push({ id: "late-post", method: "POST", path: "/api/alerts", query: {}, resource: "fetch", transport: "fetch", completed: false,
    status: null, failure: "net::ERR_FAILED", captureError: "response body unavailable", hasCsp: false, input: { email: "test@example.test", target_price: "1.25" }, components: [], bodySha256: null, bytes: null });
  f.save(); assert.equal(f.check().outcome, "invalid", "stale derived request proof rejected despite rehashed strict export");
  e.requestReconciliation = reconcileRequests(e); f.save(); const r = f.check(); assert.equal(r.outcome, "blocked", r.invalid.join("; "));
  assert.equal(r.cells.find((c) => c.derived).derived.requestOutcome, "unknown");
});

const retainedFolder = join(repo, "bench/fullstack-browser/work/lifecycle/w28");
test("retained real w28 stays blocked and raw lifecycle/DOM/asset tampering cannot hide behind rehashed projections", { skip: !existsSync(join(retainedFolder, "summary.json")) }, async (t) => {
  const summary = JSON.parse(readFileSync(join(retainedFolder, "summary.json"))), cell = Object.values(summary.cells).flat().find((c) => c.evidence), original = structuredClone(cell.evidence);
  const derive = (e) => {
    e.platformRetirementProofs = e.steps.filter((s) => s.platformRetirement).map((s) => ({ action: s.action.id,
      proof: validatePlatformRetirement(e.platformLifecycle, { ...s.platformRetirement, observationMs: settings.observationMs }) }));
    e.platformCleanupProof = validatePlatformRetirement(e.platformLifecycle, { realm: e.nativeCleanup.before.realm, retiredAt: e.nativeCleanup.navigation.at, observationMs: settings.observationMs });
    e.noJSRequestProof = classifyNoJSRequests(e.platformLifecycle);
  };
  const f = fixture(t, summary);
  for (const app of Object.keys(summary.builds)) writeFileSync(join(f.folder, `build-${app}.log`), readFileSync(join(retainedFolder, `build-${app}.log`)));
  // The historical journal lacks newer identity/clock receipts. Its old positive
  // derived summaries are stale, not evidence that current replay may promote.
  const before = treeHashes(retainedFolder), historical = f.check();
  assert.equal(historical.outcome, "invalid"); assert.equal(historical.qualificationPassed, false);
  original.platformRetirementProofs = original.steps.filter((s) => s.platformRetirement).map((s) => ({ action: s.action.id,
    proof: validatePlatformRetirement(original.platformLifecycle, { ...s.platformRetirement, observationMs: settings.observationMs }) }));
  original.platformCleanupProof = validatePlatformRetirement(original.platformLifecycle, { realm: original.nativeCleanup.before.realm,
    retiredAt: original.nativeCleanup.navigation.at, observationMs: settings.observationMs });
  original.noJSRequestProof = classifyNoJSRequests(original.platformLifecycle);
  cell.evidence = structuredClone(original); f.save();
  const r = f.check(); assert.equal(r.outcome, "blocked", r.invalid.join("; ")); assert.equal(r.qualificationPassed, false);
  assert.equal(r.cells.find((c) => c.derived).derived.noJS, "unknown");
  for (const [name, mutate, rederive] of [
    ["all native commits deleted", (e) => { e.platformLifecycle.events = e.platformLifecycle.events.filter((r) => r.event !== "Page.frameNavigated"); }],
    ["all network receipts deleted", (e) => { e.platformLifecycle.events = e.platformLifecycle.events.filter((r) => !r.event.startsWith("Network.")); }],
    ["asset response deleted", (e) => { e.platformLifecycle.events = e.platformLifecycle.events.filter((r) => !(r.event === "Network.responseReceived" && r.type === "Stylesheet")); }],
    ["document method nulled", (e) => { e.platformLifecycle.events.find((r) => r.event === "Network.requestWillBeSent").method = null; }],
    ["DOM text edited", (e) => { e.steps[0].dom.page.title = "Forged title"; }],
    ["SSR hash malformed", (e) => { e.steps[0].document.responseSha256 = "malformed"; }],
    ["SSR hash conflicts with browser response", (e) => { e.steps[0].document.responseSha256 = "0".repeat(64); }],
    ["SSR status conflicts with browser response", (e) => { e.steps[0].document.status = 404; }],
    ["SSR URL conflicts with browser response", (e) => { e.steps[0].document.url.path = "/unrelated"; }],
    ["negative action duration", (e) => { e.steps[0].timing.dispatchMs = -1; }],
    ["backwards action durations", (e) => { e.steps[0].timing.visibleChangeObservedMs = e.steps[0].timing.settledObservedMs + 1; }],
    ["boolean readiness time", (e) => { e.readiness.actionableObservedMs = true; }],
    ["final boundary before all actions", (e) => { e.requestLedgerEndedAt = e.clock.startedAt; }],
    ["initial independent read HTTP 500", (e) => { e.storeBefore.status = 500; }],
    ["write independent read HTTP 500", (e) => { e.steps.find((r) => r.readback?.outcome === "read").readback.status = 500; }],
    ["independent read from form response", (e) => { const r = e.steps.find((r) => r.readback?.outcome === "read"); r.readback.path = r.action.path; }],
    ["mutation baseline read HTTP 500", (e) => { e.mutationProbes.before.status = 500; }],
    ["other session read HTTP 500", (e) => { e.mutationProbes.otherContext.after.status = 500; }],
    ["rejection read HTTP 500", (e) => { e.mutationProbes.attempts[0].readback.status = 500; }],
    ["baseline after first action", (e) => { e.resourceBaseline.at = e.clock.startedAt + e.steps[1].at; }],
    ["actual lifecycle receipt after final ledger", (e) => { e.requestLedgerEndedAt = e.platformLifecycle.boundaries.endedAt + 1; e.platformLifecycle.events.at(-1).receivedAt = e.requestLedgerEndedAt + 100; }, true],
    ["cleanup before journey", (e) => { const c = e.nativeCleanup, shift = c.before.at - e.clock.startedAt; for (const key of ["before", "navigation", "after"]) c[key].at -= shift; e.cleanup.nativePageScope = structuredClone(c); }, true],
    ["DOM resource JS profile contradiction", (e) => { e.steps[0].resourcesAtDOM.scriptExecutionEnabled = !e.environment.js; }],
    ["pre-baseline target receipt before case", (e) => { e.platformLifecycle.events[0].receivedAt = e.clock.startedAt - 1; }, true],
    ["target request starts after its receipt", (e) => { const r = e.platformLifecycle.events.find((r) => r.event === "Target.getTargets"); r.startedAt = r.receivedAt + 1; }, true],
    ["target inventory after startup boundary", (e) => { e.platformLifecycle.events.find((r) => r.event === "Target.getTargets").receivedAt = e.resourceBaseline.at; }, true],
    ["realm association before native context", (e) => { e.platformLifecycle.realms[0].observedAt = e.clock.startedAt; }, true],
    ["dependent parser before resource capture", (e) => { e.platformLifecycle.documents[0].observedAt = e.resourceBaseline.at; }, true],
    ["parser identity finishes after terminal", (e) => { const d = e.platformLifecycle.documents[0]; d.identityObservation = { startedAt: d.observedAt + 1, finishedAt: e.platformLifecycle.boundaries.endedAt + 1 }; }, true],
    ["lifecycle completion after terminal", (e) => { e.platformLifecycle.events.find((r) => r.event === "unique-context-read-probe").finishedAt = e.platformLifecycle.boundaries.endedAt + 1; }, true],
    ["observer failure after terminal", (e) => { e.platformLifecycle.observationFailures.push({ phase: "observer-failed", at: e.platformLifecycle.boundaries.endedAt + 1 }); }, true],
    ["post-cleanup parser before cleanup", (e) => { e.platformLifecycle.documents.at(-1).observedAt = e.nativeCleanup.before.at - 1; }, true],
    ["retirement probe before action capture", (e) => { const r = e.steps.find((r) => r.platformRetirementProbe); r.platformRetirementProbe.receivedAt = r.resources.at - 1; }, true],
    ["post-harness prefix changed", (e) => { e.harnessClosedLifecycle.events[0].receivedAt += 1; }, true],
    ["DOM resource scope changed", (e) => { e.steps[0].resourcesAtDOM.scope = "unobserved-scope"; }],
    ["initial store changed", (e) => { e.storeBefore.alerts.push({ item_id: "item_2", email: "unexpected@example.test", target_minor: 125 }); }],
    ["mutation store emptied", (e) => { e.mutationProbes.before.alerts = []; }],
    ["fresh worker zeros invented", (e) => { e.nativeCleanup.retired.owned = Object.fromEntries(["subscriptions", "connections", "listeners", "timers", "pendingTasks"].map((k) => [k, 0])); }],
  ]) await t.test(name, () => {
    cell.evidence = structuredClone(original); mutate(cell.evidence); if (rederive) derive(cell.evidence);
    f.save(); assert.equal(f.check().outcome, "invalid", name);
  });
  for (const [name, mutate] of [
    ["absent SSR observation", (e) => { delete e.steps[0].document; }],
    ["absent SSR hash", (e) => { delete e.steps[0].document.responseSha256; }],
    ["absent SSR status", (e) => { delete e.steps[0].document.status; }],
    ["absent SSR URL", (e) => { delete e.steps[0].document.url; }],
    ["absent action timing", (e) => { delete e.steps[0].timing; }],
    ["absent readiness", (e) => { delete e.readiness; }],
  ]) await t.test(name, () => {
    cell.evidence = structuredClone(original); mutate(cell.evidence); f.save();
    const result = f.check(); assert.equal(result.outcome, "blocked", result.invalid.join("; "));
    assert.deepEqual(result.invalid, []); assert.equal(result.qualificationPassed, false);
  });
  cell.evidence = structuredClone(original);
  cell.evidence.platformLifecycle.events = cell.evidence.platformLifecycle.events.filter((r) => r.event !== "Page.frameNavigated");
  cell.evidence.harnessClosedLifecycle.events = cell.evidence.harnessClosedLifecycle.events.filter((r) => r.event !== "Page.frameNavigated");
  const e = cell.evidence;
  e.platformRetirementProofs = e.steps.filter((s) => s.platformRetirement).map((s) => ({ action: s.action.id, proof: validatePlatformRetirement(e.platformLifecycle, { ...s.platformRetirement, observationMs: settings.observationMs }) }));
  e.platformCleanupProof = validatePlatformRetirement(e.platformLifecycle, { realm: e.nativeCleanup.before.realm, retiredAt: e.nativeCleanup.navigation.at, observationMs: settings.observationMs });
  e.noJSRequestProof = classifyNoJSRequests(e.platformLifecycle); f.save();
  const unknown = f.check(); assert.equal(unknown.outcome, "blocked", unknown.invalid.join("; ")); assert.equal(unknown.cells.find((c) => c.derived).derived.noJS, "unknown");
  assert.deepEqual(treeHashes(retainedFolder), before, "historical captures remain byte-identical");
});
