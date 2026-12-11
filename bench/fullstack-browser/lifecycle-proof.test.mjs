// Actual Chromium apparatus receipts, never a contender or fabricated oracle capture.
import test from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { createHash, randomUUID } from "node:crypto";
import { performance } from "node:perf_hooks";
import { setTimeout as delay } from "node:timers/promises";
import { chromium } from "@playwright/test";
import { PlatformLifecycle, validatePlatformRetirement, classifyNoJSRequests, nativeNetworkRequests,
  startupOmniboxTarget, unfilteredTargetDiscovery } from "./lifecycle.mjs";
import { replayWorkerAbsence } from "./native-lifetimes.mjs";
import { launchNativeChromium } from "./run.mjs";
import { ResourceAudit, installResourceObserver } from "./resources.mjs";
import { closeObservedContext, nativeDOM, observeNetwork, observedContext } from "./observe.mjs";
import { reconcileNativeNetwork } from "./ledger.mjs";
import { runJourney } from "./journey.mjs";
import { replayJSReplacement } from "./document-navigation.mjs";
import { settings } from "./contract.mjs";
import { records as fixtureRecords } from "../marketplace/fixtures.mjs";
import { labels } from "../marketplace/records.mjs";
import { referenceHtml } from "../marketplace/reference.mjs";
import { createBrowserPlan } from "../workloads/browser.mjs";

// CI hints only. The journal and the replay verdict are never changed.
function uncoveredTargetDiagnostic(journal) {
  const { events, boundaries, target: page } = journal;
  const initial = events.find((e) => e.event === "Target.getTargets" && e.phase === "initial");
  const terminal = events.find((e) => e.event === "Target.getTargets" && e.phase === "terminal");
  const discovery = unfilteredTargetDiscovery(events, initial);
  const omnibox = initial && terminal ? startupOmniboxTarget(journal, initial, terminal, discovery) : undefined;
  const discoveryIndex = events.indexOf(discovery);
  const types = ["browser_ui", "iframe", "other", "background_page", "webview", "portal", "prerender"];
  const schemes = ["chrome:", "chrome-untrusted:", "about:", "http:", "https:", "data:", "blob:", "devtools:"];
  const rows = new Map(), subjects = new Map();
  function observe(t, observation, phase, index) {
    if (rows.size === 8 || !t?.target || !t.type || t.target === omnibox
      || ["page", "browser", "tab"].includes(t.type) || /worker/.test(t.type)) return;
    const scope = t.context === page.context ? "app-context" : t.context === null ? "contextless"
      : t.opener === page.target ? "app-opener" : null;
    if (!scope) return;
    if (!subjects.has(t.target)) subjects.set(t.target, subjects.size + 1);
    const row = { subject: subjects.get(t.target), observation, phase,
      discovery: discoveryIndex < 0 ? "missing" : index < discoveryIndex ? "before-ack" : "after-ack",
      type: types.includes(t.type) ? t.type : "unrecognized",
      scheme: schemes.includes(t.scheme) ? t.scheme : t.scheme === null ? "absent" : "unrecognized", scope,
      omniboxMarked: t.startupOmnibox === true, openerPresent: typeof t.opener === "string",
      openerFramePresent: typeof t.openerFrame === "string" };
    rows.set(JSON.stringify(row), row);
  }
  for (const [index, e] of events.entries()) {
    if (e.receivedAt > boundaries.endedAt || rows.size === 8) break;
    if (e === initial) for (const t of e.targets) observe(t, "initial", "startup", index);
    if (e === terminal) for (const t of e.targets) observe(t, "terminal", "terminal", index);
    if (e.event === "Target.targetCreated" || e.event === "Target.targetInfoChanged") {
      const phase = e.receivedAt < boundaries.applicationStartedAt ? "startup"
        : e.receivedAt < boundaries.terminalStartedAt ? "application" : "terminal";
      observe(e, e.event === "Target.targetCreated" ? "created" : "changed", phase, index);
    }
  }
  return [...rows.values()];
}

function assertHomeReplay(saved, live, replay, expected) {
  const { platformLifecycle: journal, cleanup, harnessClosedLifecycle } = saved;
  assert.deepEqual({ live: live.outcome, saved: replay.outcome }, { live: expected, saved: expected },
    JSON.stringify({ reason: replay.reason, seal: journal.boundaries.endedAt, started: cleanup.closeStartedAt,
      completed: cleanup.closeCompletedAt, failures: harnessClosedLifecycle.observationFailures.map(({ phase, at }) => ({ phase, at })),
      uncoveredTargets: replay.reason?.includes("uncovered-native-target-type") ? uncoveredTargetDiagnostic(journal) : undefined }));
}

test("uncovered target diagnostic reports bounded classes without reflecting journal strings", () => {
  const page = { target: "privatePage", context: "privateContext", type: "page", scheme: "about:" };
  const omnibox = { target: "privateOmnibox", context: page.context, type: "browser_ui", scheme: "chrome:", path: null,
    opener: null, openerFrame: null, startupOmnibox: true };
  const target = { target: "privateTarget", context: "privateOtherContext", type: "privateType", scheme: "privateScheme:",
    path: "/privatePath", url: "https://example.invalid/privateUrl", opener: page.target, openerFrame: "privateFrame" };
  const created = (row, receivedAt) => ({ ...row, event: "Target.targetCreated", receivedAt });
  const inventory = (phase, startedAt, targets) => ({ event: "Target.getTargets", phase, startedAt, receivedAt: startedAt + 1, targets });
  const journal = {
    schema: "native-browser-platform-lifetimes/v2", target: page, observationFailures: [],
    boundaries: { startedAt: 5, applicationStartedAt: 6, terminalStartedAt: 10, endedAt: 12 },
    events: [
      ...["Runtime", "Page", "Network"].map((domain) => ({ event: "domain-enabled", domain, receivedAt: 0 })),
      created(page, 1), created(omnibox, 1),
      { event: "Target.setDiscoverTargets", params: { discover: true }, result: {}, startedAt: 1, receivedAt: 2 },
      inventory("initial", 3, [page, omnibox]),
      created({ ...target, target: "privateUnrelated", type: "iframe", opener: null }, 7),
      created(target, 8),
      { ...target, event: "Target.targetInfoChanged", receivedAt: 9 },
      inventory("terminal", 10, [page, omnibox, target, { ...target, target: "privateUnrelated", type: "iframe", opener: null }]),
      created({ ...target, type: "webview", context: page.context }, 13),
    ],
  };
  const { blocked } = replayWorkerAbsence(journal);
  assert.deepEqual(blocked, ["uncovered-native-target-type"]);
  function failureDetails(reason) {
    const saved = { platformLifecycle: journal, cleanup: { closeStartedAt: 12, closeCompletedAt: 14 },
      harnessClosedLifecycle: { observationFailures: [] } };
    let detail;
    assert.throws(() => assertHomeReplay(saved, { outcome: "proved" }, { outcome: "unknown", reason }, "proved"), (error) => {
      assert.equal(error.code, "ERR_ASSERTION");
      assert.doesNotMatch(error.message, /private|example\.invalid/);
      detail = JSON.parse(error.message.split("\n", 1)[0]);
      return true;
    });
    return detail;
  }
  const reason = `JS replacement worker/long-lived peer absence unproved: ${blocked.join("; ")}`;
  const targetDetails = { subject: 1, discovery: "after-ack", type: "unrecognized", scheme: "unrecognized",
    scope: "app-opener", omniboxMarked: false, openerPresent: true, openerFramePresent: true };
  assert.deepEqual(failureDetails(reason).uncoveredTargets, [
    { ...targetDetails, observation: "created", phase: "application" },
    { ...targetDetails, observation: "changed", phase: "application" },
    { ...targetDetails, observation: "terminal", phase: "terminal" },
  ]);
  assert.ok(!Object.hasOwn(failureDetails("JS replacement native observation is unbounded"), "uncoveredTargets"));
  // The exact mark can persist even when the startup history is not admitted.
  const changedOmnibox = { ...omnibox, event: "Target.targetInfoChanged", receivedAt: 2 };
  const isStartupTarget = (id) => id === page.target || id === omnibox.target;
  const startupEvents = journal.events.filter((e) => !e.target || isStartupTarget(e.target))
    .map((e) => e.targets ? { ...e, targets: e.targets.filter((t) => isStartupTarget(t.target)) } : e);
  assert.deepEqual(replayWorkerAbsence({ ...journal, events: startupEvents }).blocked, []);
  for (const phase of ["initial", "terminal"]) {
    const incomplete = { ...journal, events: startupEvents.filter((e) => e.phase !== phase) };
    const rows = uncoveredTargetDiagnostic(incomplete);
    assert.deepEqual(rows.map(({ observation, omniboxMarked }) => [observation, omniboxMarked]),
      [["created", true], [phase === "initial" ? "terminal" : "initial", true]]);
  }
  startupEvents.splice(startupEvents.findIndex((e) => e.phase === "initial"), 0, changedOmnibox);
  assert.deepEqual(replayWorkerAbsence({ ...journal, events: startupEvents }).blocked, ["uncovered-native-target-type"]);
  journal.events.splice(journal.events.findIndex((e) => e.phase === "initial"), 0, changedOmnibox);
  const diagnosed = failureDetails(reason).uncoveredTargets;
  assert.deepEqual(diagnosed.filter((r) => r.subject === 1).map(({ observation, discovery, omniboxMarked }) =>
    [observation, discovery, omniboxMarked]), [
    ["created", "before-ack", true], ["changed", "after-ack", true],
    ["initial", "after-ack", true], ["terminal", "after-ack", true],
  ]);
  assert.ok(diagnosed.filter((r) => r.subject === 2).every((r) => !r.omniboxMarked));
  journal.events.splice(journal.events.indexOf(changedOmnibox), 1);
  journal.events.splice(-2, 0, ...["chrome:", "chrome-untrusted:", "about:", "http:", "https:", "data:", "blob:", "devtools:"]
    .map((scheme) => created({ ...target, type: "browser_ui", scheme, context: null }, 9)));
  const bounded = failureDetails(reason).uncoveredTargets;
  assert.equal(bounded.length, 8);
  assert.deepEqual(bounded[2], { ...targetDetails, observation: "created", phase: "application", type: "browser_ui",
    scheme: "chrome:", scope: "contextless" });
});

test("context closure records both clocks at the same boundaries", async (t) => {
  const { browser } = await launchNativeChromium(chromium);
  t.after(() => browser.close());
  const observation = { contexts: [], byContext: new Map(), byRequest: new Map() };
  const context = await observedContext(browser, {}, observation, "application");
  await context.newPage();
  const { closeStartedAt, closeCompletedAt } = await closeObservedContext(browser, context, observation);
  const [row] = observation.contexts;
  assert.equal(row.closeStartedAt, Math.floor(performance.timeOrigin + closeStartedAt));
  assert.equal(row.closeCompletedAt, Math.floor(performance.timeOrigin + closeCompletedAt));
  assert.ok(row.closeStartedAt <= row.closeEventAt && row.closeEventAt <= row.closeCompletedAt && row.absentAfter);
});

test("reconcile only Chromium's default icon attempt canceled before the HTTP stack", { timeout: 30000 }, async (t) => {
  let receivedIcons = 0;
  const server = createServer((req, res) => {
    if (req.url === "/favicon.ico") { receivedIcons++; res.writeHead(204); res.end(); return; }
    res.setHeader("content-type", "text/html");
    const link = { "/header-prefetch": "prefetch", "/header-preload": "preload; as=fetch" }[req.url];
    if (link) res.setHeader("link", `</favicon.ico>; rel=${link}`);
    const explicit = {
      "/image": '<img src="/favicon.ico" alt="">',
      "/fetch": '<script>fetch("/favicon.ico").catch(() => {});</script>',
      "/prefetch": '<link rel="prefetch" href="/favicon.ico">',
    };
    const head = link || req.url === "/late-icon" ? '<head><link id="late" rel="icon" href="data:,"></head>' : "";
    res.end(`<!doctype html>${head}<h1>Icon fixture</h1>${explicit[req.url] ?? ""}`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    ({ browser } = await launchNativeChromium(chromium));
    const base = `http://127.0.0.1:${server.address().port}`;
    for (const [path, route, js, explicitType] of [
      ["/js", true, true], ["/no-js", true, false], ["/image", true, false, "Image"],
      ["/fetch", true, true, "Fetch"], ["/prefetch", true, false, "Other"], ["/on-wire", false, true], ["/late-icon", true, true],
      ["/response-only", true, true],
      ["/header-prefetch", true, true], ["/header-prefetch", true, false],
      ["/header-preload", true, true], ["/header-preload", true, false],
    ]) await t.test(path.startsWith("/header-") ? `${path} js=${js}` : path, async () => {
      const context = await browser.newContext({ javaScriptEnabled: js, serviceWorkers: "block" });
      try {
        await context.addInitScript(installResourceObserver);
        if (route) await context.route("**/*", (r) => r.continue());
        const page = await context.newPage(), cdp = await context.newCDPSession(page), network = observeNetwork(page);
        const lifecycle = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: js });
        await lifecycle.enable(); network.attachCDP(cdp, lifecycle); await lifecycle.enableDomains();
        await lifecycle.startObservation(); lifecycle.markApplicationStart();
        const audit = new ResourceAudit(page, cdp, js, lifecycle), before = receivedIcons;
        const header = path.startsWith("/header-");
        const normal = path === "/js" || path === "/no-js" || path === "/response-only" || header;
        const [, canceled] = await Promise.all([page.goto(base + path),
          ...(normal ? [once(cdp, "Network.loadingFailed", { signal: AbortSignal.timeout(2500) })] : [])]);
        if (path === "/response-only") cdp.emit("Network.responseReceivedExtraInfo", {
          requestId: canceled[0].requestId, statusCode: 204, headers: { "set-cookie": "must-not-be-retained" },
        });
        const resources = await audit.checkpoint();
        const dom = { observer: randomUUID(), scope: resources.scope, url: { path }, native: await page.evaluate(nativeDOM) };
        await lifecycle.recordDocument(dom, resources);
        await network.drain();
        let landingSettledAt;
        if (path === "/late-icon") landingSettledAt = performance.now();
        await lifecycle.finishObservation({ observationMs: 250 }, async () => {
          if (path === "/late-icon") {
            const canceled = once(cdp, "Network.loadingFailed", { signal: AbortSignal.timeout(2500) });
            await page.evaluate(() => { document.getElementById("late").href = "/favicon.ico"; });
            await canceled;
          }
          await network.drain();
        });
        await network.drain();
        const j = JSON.parse(JSON.stringify(lifecycle.snapshot()));
        const dispatch = j.events.find((e) => e.event === "Network.requestWillBeSent" && e.path === "/favicon.ico"
          && e.type === (explicitType ?? "Other") && (e.initiator.type === "other") === !explicitType);
        assert.ok(dispatch, "real Chromium dispatched the control");
        assert.equal(receivedIcons > before, !route, "HTTP server independently witnesses the wire boundary");
        assert.ok(!network.rows.some((r) => r.path === "/favicon.ico"), "Playwright omitted this URL");
        const e = { platformLifecycle: j, requestLedger: network.rows,
          steps: [{ dispatchStartedAt: j.boundaries.applicationStartedAt, resources, dom }],
          ...(landingSettledAt === undefined ? {} : { nativeCleanup: { navigation: { at: j.boundaries.applicationStartedAt }, landingSettledAt } }) };
        const result = reconcileNativeNetwork(e, !js);
        if (header) {
          const terminal = j.events.find((row) => row.event === "Network.loadingFailed" && row.request === dispatch.request);
          assert.equal(terminal?.canceled, true);
          assert.ok(!j.events.some((row) => row.request === dispatch.request
            && ["Network.requestWillBeSentExtraInfo", "Network.responseReceivedExtraInfo", "Network.responseReceived"].includes(row.event)));
          assert.equal(result.outcome, "unknown", "a canceled Link request is not the default icon");
          assert.equal(dispatch[path === "/header-prefetch" ? "prefetchPurpose" : "linkPreload"], true);
          return;
        }
        if (explicitType || !route) { assert.equal(result.outcome, "unknown"); return; }
        if (path === "/response-only") {
          const receipt = j.events.find((row) => row.event === "Network.responseReceivedExtraInfo" && row.request === dispatch.request);
          assert.deepEqual(Object.keys(receipt ?? {}).sort(), ["event", "receivedAt", "request"]);
          assert.equal(result.outcome, "unknown", "a response on the wire replaces the pre-wire interpretation");
          return;
        }
        if (path === "/late-icon") {
          assert.ok(dispatch.receivedAt > j.boundaries.terminalStartedAt && dispatch.receivedAt > landingSettledAt);
          assert.equal(result.outcome, "unknown");
          return;
        }
        assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
        assert.equal(result.browserAttempts.length, 1);
        assert.equal(result.browserAttempts[0].dispatch.request, dispatch.request);
        assert.ok(result.requests.every((x) => x.dispatch.path !== "/favicon.ico"));
        const clocks = j.events.filter((r) => r.event === "native-clock-sample"
          && ["initial-native-clock", "terminal-native-clock"].includes(r.phase));
        const earliestDispatch = Math.max(...clocks.map((r) => r.startedAt - r.at * 1000)) + dispatch.at * 1000;
        assert.ok(earliestDispatch < dispatch.receivedAt);
        // Leave the native document/dispatch order intact; only move the action inside the delivery gap.
        const latestDispatch = Math.min(dispatch.receivedAt, Math.min(...clocks.map((r) => r.receivedAt - r.at * 1000)) + dispatch.at * 1000);
        assert.ok(earliestDispatch < latestDispatch);
        for (const upper of [dispatch.receivedAt, latestDispatch]) {
          const delayed = reconcileNativeNetwork({ ...e, steps: [{ ...e.steps[0], dispatchStartedAt: (earliestDispatch + upper) / 2 }] }, !js);
          assert.match(delayed.reasons.join("; "), /in-window action or landing document assignment/);
        }
        const documentRequest = result.requests.find((r) => r.dispatch.type === "Document").dispatch.request;
        for (const matching of [false, true]) {
          cdp.emit("Network.responseReceivedExtraInfo", { requestId: matching ? dispatch.request : documentRequest,
            statusCode: 204, headers: { "set-cookie": "must-not-be-retained" } });
          const closed = lifecycle.snapshot(), receipt = closed.events.at(-1);
          assert.ok(receipt.receivedAt >= j.boundaries.endedAt);
          assert.deepEqual(Object.keys(receipt).sort(), ["event", "receivedAt", "request"]);
          const replay = reconcileNativeNetwork({ ...e, harnessClosedLifecycle: closed }, !js);
          assert.equal(replay.outcome, matching ? "unknown" : "reconciled", "only a matching late response contradicts the icon");
          if (matching) assert.deepEqual(replay.reasons, ["Post-seal network receipt contradicts a pre-wire icon attempt"]);
          if (!matching) assert.deepEqual(replay, result, "late evidence cannot add admitted observations");
        }
        const otherObserver = { ...dom, observer: randomUUID() };
        assert.equal(reconcileNativeNetwork({ ...e, steps: [{ ...e.steps[0], dom: otherObserver }] }, !js).outcome, "unknown",
          "The phase cannot use a matching loader observed by a different DOM read");
        for (const mutate of [
          (copy) => { copy.events.find((x) => x.request === dispatch.request && x.event === dispatch.event).at =
            copy.events.find((x) => x.event === "native-clock-sample" && x.phase === "initial-native-clock").at; },
          (copy) => { copy.events.find((x) => x.request === dispatch.request && x.event === dispatch.event).prefetchPurpose = true; },
          (copy) => { copy.events.find((x) => x.request === dispatch.request && x.event === dispatch.event).linkPreload = true; },
          (copy) => { copy.events.find((x) => x.request === dispatch.request && x.event === dispatch.event).urlSha256 = "0".repeat(64); },
          (copy) => { copy.events.find((x) => x.request === dispatch.request && x.event === "Network.loadingFailed").canceled = false; },
          (copy) => { copy.events.find((x) => x.request === dispatch.request && x.event === dispatch.event).loader = "another-loader"; },
          (copy) => { delete copy.events.find((x) => x.event === "Page.frameNavigated" && x.loader === dispatch.loader).defaultIconSha256; },
          (copy) => { delete copy.documents[0].identityObservation.loopbackPort; },
          (copy) => {
            const forged = "0".repeat(64);
            copy.events.find((x) => x.event === "Page.frameNavigated" && x.loader === dispatch.loader).iconDocumentSha256 = forged;
            copy.events.find((x) => x.request === dispatch.request && x.event === dispatch.event).document.urlSha256 = forged;
          },
          (copy) => {
            const i = copy.events.findIndex((x) => x.request === dispatch.request && x.event === dispatch.event);
            copy.events.splice(i + 1, 0, { event: "Network.requestWillBeSentExtraInfo", request: dispatch.request, at: dispatch.at, receivedAt: dispatch.receivedAt });
          },
          (copy) => {
            const i = copy.events.findIndex((x) => x.request === dispatch.request && x.event === dispatch.event);
            copy.events.splice(i + 1, 0, { event: "Network.responseReceivedExtraInfo", request: dispatch.request, receivedAt: dispatch.receivedAt });
          },
          (copy) => {
            const terminal = copy.events.findIndex((x) => x.request === dispatch.request && x.event === "Network.loadingFailed");
            copy.events.push({ ...copy.events.splice(terminal, 1)[0], receivedAt: copy.boundaries.endedAt + 1 });
          },
        ]) {
          const copy = structuredClone(j); mutate(copy);
          assert.equal(reconcileNativeNetwork({ ...e, platformLifecycle: copy }, !js).outcome, "unknown");
        }
        const copy = structuredClone(j);
        const forged = createHash("sha256").update(base + "/favicon.ico?not-default=1").digest("hex");
        copy.events.find((x) => x.request === dispatch.request && x.event === dispatch.event).urlSha256 = forged;
        copy.events.find((x) => x.event === "Page.frameNavigated" && x.loader === dispatch.loader).defaultIconSha256 = forged;
        assert.equal(reconcileNativeNetwork({ ...e, platformLifecycle: copy }, !js).outcome, "unknown", "matching digests cannot admit a query-bearing icon");
      } finally { await context.close(); }
    });
  } finally { await browser?.close(); server.close(); }
});

test("retained Home binds only its in-window pre-wire icon to the original HTTP commit", { timeout: 30000 }, async (t) => {
  const item = "/marketplace/en-US/item_1", icon = "/favicon.ico", wire = [];
  const server = createServer((req, res) => {
    wire.push(req.url);
    if (req.url === icon) { res.writeHead(204); res.end(); return; }
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><link id="icon" rel="icon" href="data:,"><header><a href="/">Home</a></header>
      <article class="marketplace">Item</article><script>
        document.querySelector("header a").onclick = (event) => {
          event.preventDefault();
          history.pushState({}, "", "/");
          document.querySelector("article").replaceWith(document.createElement("main"));
        };
      </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    ({ browser } = await launchNativeChromium(chromium));
    const base = `http://127.0.0.1:${server.address().port}`;
    const urlSha = (path) => createHash("sha256").update(base + path).digest("hex");
    for (const mode of ["icon", "on-wire", "fetch", "prefetch", "late"]) await t.test(mode, async () => {
      wire.length = 0;
      const context = await browser.newContext({ serviceWorkers: "block" });
      try {
        await context.addInitScript(installResourceObserver);
        if (mode !== "on-wire") await context.route("**/*", (r) => mode === "fetch" && r.request().url() === base + icon
          ? r.abort("aborted") : r.continue());
        const page = await context.newPage(), cdp = await context.newCDPSession(page), network = observeNetwork(page);
        const lifecycle = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: true, leptosHome: true });
        await lifecycle.enable(); network.attachCDP(cdp, lifecycle); await lifecycle.enableDomains();
        await lifecycle.startObservation(); lifecycle.markApplicationStart();
        const audit = new ResourceAudit(page, cdp, true, lifecycle);
        const record = async (sample, history) => {
          const dom = { observer: sample.observer, scope: sample.scope, url: sample.document, native: await page.evaluate(nativeDOM) };
          await lifecycle.recordDocument(dom, sample, history);
          return dom;
        };
        await page.goto(base + item, { timeout: 3000 });
        const opening = await audit.checkpoint(), dom = await record(opening), before = await audit.checkpoint();
        const changed = once(cdp, "Page.navigatedWithinDocument", { signal: AbortSignal.timeout(3000) });
        const clickedAt = performance.now();
        await page.locator("header a").click({ timeout: 3000 });
        const [change] = await changed;
        assert.equal(change.navigationType, "historyApi");
        assert.equal(change.url, base + "/");
        const trigger = async () => {
          const terminal = once(cdp, mode === "on-wire" ? "Network.loadingFinished" : "Network.loadingFailed",
            { signal: AbortSignal.timeout(3000) });
          await page.evaluate((mode) => {
            if (mode === "fetch") void fetch("/favicon.ico").catch(() => {});
            else if (mode === "prefetch")
              document.head.append(Object.assign(document.createElement("link"), { rel: "prefetch", href: "/favicon.ico" }));
            else document.querySelector("#icon").href = "/favicon.ico";
          }, mode);
          await terminal;
        };
        if (mode !== "late") await trigger();
        const after = await audit.checkpoint();
        await record(after, { clickedAt, seenAt: after.at });
        if (mode === "late") await trigger();
        await network.drain();
        const journal = await lifecycle.finishObservation({ observationMs: 50 }, () => network.drain());
        const saved = JSON.parse(JSON.stringify({ architecture: "leptos", environment: { js: true }, platformLifecycle: journal,
          requestLedger: network.rows, steps: [{ dispatchStartedAt: journal.boundaries.applicationStartedAt, resources: opening, dom }],
          nativeCleanup: { before, after, navigation: { via: "native-header-link", path: "/", at: clickedAt } } }));
        const [original, home] = journal.documents;
        const history = journal.events.find((r) => r.event === "Page.navigatedWithinDocument");
        const dispatches = journal.events.filter((r) => r.event === "Network.requestWillBeSent" && r.path === icon);
        assert.equal(dispatches.length, 1);
        const [dispatch] = dispatches, chain = journal.events.filter((r) => r.request === dispatch.request);
        assert.equal(before.realm, after.realm);
        assert.notEqual(before.scope, after.scope);
        assert.equal(original.identityObservation.uniqueId, home.identityObservation.uniqueId);
        assert.equal(original.loader, home.loader);
        assert.deepEqual([dispatch.frame, dispatch.loader, dispatch.document.urlSha256], [history.frame, history.loader, urlSha("/")]);
        const native = nativeNetworkRequests(saved.platformLifecycle);
        assert.equal(native.historyHomes.length, 1);
        assert.deepEqual(wire, mode === "on-wire" ? [item, icon] : [item]);
        const result = reconcileNativeNetwork(saved);
        if (mode === "on-wire") {
          assert.ok(chain.some((r) => r.event === "Network.requestWillBeSentExtraInfo"));
          assert.ok(chain.some((r) => r.event === "Network.responseReceivedExtraInfo"));
          assert.equal(native.browserAttempts.length, 0);
          assert.ok(native.requests.some(({ dispatch: row }) => row.request === dispatch.request));
          return;
        }
        const [start, end] = chain;
        assert.deepEqual(chain.map((r) => r.event), ["Network.requestWillBeSent", "Network.loadingFailed"]);
        assert.ok(end.canceled && end.errorText === "net::ERR_ABORTED");
        assert.ok(!network.rows.some((r) => r.path === icon));
        if (mode !== "icon") {
          if (mode === "late") assert.ok(start.receivedAt > after.at);
          if (mode === "fetch") assert.equal(start.type, "Fetch");
          if (mode === "prefetch") assert.equal(start.prefetchPurpose, true);
          assert.deepEqual(result.reasons, ["Native/network-stack dispatch multiplicity differs"]);
          assert.equal(result.outcome, "unknown");
          return;
        }
        assert.deepEqual([start.method, start.type, start.initiator.type], ["GET", "Other", "other"]);
        assert.ok(clickedAt <= history.receivedAt && history.receivedAt < start.receivedAt && end.receivedAt <= after.at);
        assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
        assert.deepEqual(result.browserAttempts.map(({ dispatch: row }) => row.request), [dispatch.request]);
        assert.ok(result.requests.every(({ dispatch: row }) => row.path !== icon));
        assert.equal(reconcileNativeNetwork(saved, false, after.at - clickedAt - 1).outcome, "unknown",
          "the retained checkpoint also has to meet the cleanup deadline");
        const historyIndex = journal.events.indexOf(history), dispatchIndex = journal.events.indexOf(dispatch);
        const [initialClock, terminalClock] = journal.events.filter((r) => r.event === "native-clock-sample"
          && ["initial-native-clock", "terminal-native-clock"].includes(r.phase));
        const offset = Math.max(...[initialClock, terminalClock].map((clock) => clock.startedAt - clock.at * 1000));
        for (const [name, change] of [
          ["missing history", (e) => e.platformLifecycle.events.splice(historyIndex, 1)],
          ["different history digest", (e) => { e.platformLifecycle.events[historyIndex].urlSha256 = urlSha("/?other=1"); }],
          ["foreign history loader", (e) => { e.platformLifecycle.events[historyIndex].loader = "other-loader"; }],
          ["wrong dispatch frame", (e) => { e.platformLifecycle.events[dispatchIndex].frame = "other-frame"; }],
          ["outgoing URL", (e) => { e.platformLifecycle.events[dispatchIndex].document = { scheme: "http:", path: item, urlSha256: urlSha(item) }; }],
          ["dispatch can precede history delivery", (e) => { e.platformLifecycle.events[dispatchIndex].at = (history.receivedAt - offset - 0.01) / 1000; }],
          ["wrong cleanup scope", (e) => { e.nativeCleanup.before.scope = "other-scope"; }],
          ["cancellation after the saved checkpoint", (e) => {
            const cutoff = (start.receivedAt + end.receivedAt) / 2;
            e.nativeCleanup.after.at = cutoff;
            e.platformLifecycle.documents.at(-1).historyHome.seenAt = cutoff;
          }],
        ]) {
          const copy = structuredClone(saved); change(copy);
          assert.equal(reconcileNativeNetwork(copy).outcome, "unknown", name);
        }
        const closed = structuredClone(saved.platformLifecycle);
        closed.events.push({ event: "Network.responseReceivedExtraInfo", request: dispatch.request, receivedAt: closed.boundaries.endedAt + 1 });
        assert.deepEqual(reconcileNativeNetwork({ ...saved, harnessClosedLifecycle: closed }).reasons,
          ["Post-seal network receipt contradicts a pre-wire icon attempt"]);
      } finally { await context.close(); }
    });
  } finally { await browser?.close(); server.close(); }
});

test("Home's pre-wire icon needs the landing document and no later response", { timeout: 60000 }, async (t) => {
  const records = fixtureRecords(), planned = createBrowserPlan({ records }).cases.find((c) => c.key === "fixture-en-US-desktop-js");
  const initial = planned.steps[0];
  const accepted = { ...planned.steps.find((s) => s.kind === "accepted-write"), path: initial.path, itemId: initial.itemId };
  const profile = { ...planned, steps: [initial, accepted] };
  const counters = async () => ({ schema: "native-browser-upstream-counters/v1", ledger: "icon-control", events: [] });
  let receivedIcons = 0, outgoing, alert = null, message = "";
  const server = createServer((req, res) => {
    if (req.url === "/favicon.ico") { receivedIcons++; res.writeHead(204); res.end(); return; }
    if (req.url === "/api/alerts") {
      res.setHeader("content-type", "application/json");
      res.end(JSON.stringify(alert && req.headers.cookie?.includes("fixture=1") ? [alert] : []));
      return;
    }
    if (req.method === "POST") {
      if (req.url !== initial.path) { res.writeHead(404); res.end(); return; }
      if (req.headers.origin !== base || req.headers["sec-fetch-site"] === "cross-site") { res.writeHead(403); res.end(); return; }
      alert = { item_id: initial.itemId, email: accepted.input.email, target_minor: 125 };
      message = labels[profile.locale].alert_set.replace(/\{(email|title|price)\}/g, (_, key) =>
        ({ email: alert.email, title: records[initial.itemId].title, price: "$1.25" })[key]);
      res.writeHead(303, { location: initial.path, "set-cookie": "fixture=1; Path=/" }); res.end(); return;
    }
    res.setHeader("content-type", "text/html");
    if (req.url === "/") {
      res.end(`<!doctype html>${outgoing || lateLandingIcon ? '<link id="home-icon" rel="icon" href="data:,">' : ""}<h1>Home</h1>`);
      return;
    }
    const click = outgoing ? ` onclick="event.preventDefault();document.getElementById('late').href='/favicon.ico';setTimeout(() => location.assign('/'), 200)"` : "";
    res.end(referenceHtml(records[initial.itemId], profile.locale, { message })
      .replace(/<base [^>]+>/, '<link id="late" rel="icon" href="data:,"><script type="application/json">{"corten":{}}</script>')
      .replace("<body>", `<body><header><a href="/"${click}>Home</a></header>`));
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  const base = `http://127.0.0.1:${server.address().port}`;
  let browser, lateLandingIcon;
  try {
    ({ browser } = await launchNativeChromium(chromium));
    const cases = [["landing Home", false], ["late landing Home", false], ["outgoing item", true],
      ["late landing Home, then wire receipt", false, "Network.responseReceivedExtraInfo"],
      ["late request extra info", false, "Network.requestWillBeSentExtraInfo"],
      ["late response extra info", false, "Network.responseReceivedExtraInfo"],
      ["late response", false, "Network.responseReceived"],
      ["late contradictory terminal", false, "Network.loadingFailed"],
      ["late redirect with same request ID", false, "Network.requestWillBeSent"],
      ["late redirect with unrelated request ID", false, "Network.requestWillBeSent", true],
      ["early observer detach", false]];
    for (const [name, old, lateReceipt, unrelated] of cases) await t.test(name, { timeout: 10000 }, async (control) => {
      outgoing = old; alert = null; message = "";
      const earlyDetach = name === "early observer detach";
      lateLandingIcon = name.startsWith("late landing Home");
      if (lateLandingIcon) {
        const { cleanup } = ResourceAudit.prototype;
        control.mock.method(ResourceAudit.prototype, "cleanup", async function (...args) {
          const observed = await cleanup.apply(this, args);
          // Trigger a real Chromium icon only after the Playwright ledger has settled.
          const canceled = once(this.cdp, "Network.loadingFailed", { signal: AbortSignal.timeout(2500) });
          await this.page.evaluate(() => { document.getElementById("home-icon").href = "/favicon.ico"; });
          await canceled;
          return observed;
        });
      }
      if (lateReceipt || earlyDetach) {
        const { finishObservation } = PlatformLifecycle.prototype;
        control.mock.method(PlatformLifecycle.prototype, "finishObservation", async function (...args) {
          const sealed = await finishObservation.apply(this, args);
          const icon = sealed.events.find((e) => e.event === "Network.requestWillBeSent" && e.path === "/favicon.ico");
          assert.ok(icon);
          if (earlyDetach) { await this.cdp.detach(); return sealed; }
          this.cdp.emit(lateReceipt, { requestId: unrelated ? "unrelated-redirect" : icon.request, frameId: icon.frame, loaderId: icon.loader,
            type: icon.type, timestamp: icon.at, statusCode: 204, headers: {}, response: { status: 204, headers: {} },
            canceled: false, errorText: "net::ERR_CONNECTION_RESET",
            ...(lateReceipt === "Network.requestWillBeSent" ? { wallTime: icon.wall / 1000, documentURL: base + icon.document.path,
              request: { method: "GET", url: base + "/redirected-test-icon", headers: {} }, initiator: { type: "other" },
              redirectResponse: { url: base + "/favicon.ico", status: 302 } } : {}) });
          return sealed;
        });
      }
      const { evidence } = await runJourney({ browser, app: "corten", base, profile, records, readback: { path: "/api/alerts" }, counters });
      const { nativeCleanup: cleanup, platformLifecycle: j } = evidence;
      assert.deepEqual(evidence.failures, []);
      assert.ok(cleanup.before.realm !== cleanup.after.realm);
      const icons = j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.path === "/favicon.ico");
      assert.equal(icons.length, 1);
      const [icon] = icons;
      const terminal = j.events.find((e) => e.event === "Network.loadingFailed" && e.request === icon.request);
      const doc = j.documents.findLast((d) => d.realm === (old ? cleanup.before : cleanup.after).realm);
      assert.ok(doc);
      assert.deepEqual([icon.frame, icon.loader, icon.document.urlSha256], [doc.frame, doc.loader, doc.identityObservation.documentSha256]);
      assert.ok(cleanup.navigation.at <= icon.receivedAt && terminal?.canceled);
      if (lateLandingIcon) {
        assert.ok(cleanup.landingSettledAt < icon.receivedAt && terminal.receivedAt < j.boundaries.terminalStartedAt);
        assert.ok(terminal.receivedAt - cleanup.navigation.at <= settings.maxCleanupMs);
        assert.deepEqual(cleanup.landingIconSettlement, { request: icon.request, dispatchReceivedAt: icon.receivedAt, terminalReceivedAt: terminal.receivedAt });
        const afterSettlement = terminal.receivedAt - cleanup.landingSettledAt, beforeTerminal = j.boundaries.terminalStartedAt - terminal.receivedAt;
        control.diagnostic(`Native cancel ${afterSettlement.toFixed(2)} ms after Playwright settlement, ${beforeTerminal.toFixed(2)} ms before terminal observation`);
      } else {
        assert.ok(terminal.receivedAt <= cleanup.landingSettledAt);
        assert.equal(cleanup.landingIconSettlement, undefined);
      }
      const landing = j.documents.findLast((d) => d.realm === cleanup.after.realm);
      const commit = j.events.find((e) => e.event === "Page.frameNavigated" && e.frame === landing.frame && e.loader === landing.loader);
      assert.ok(old ? terminal.receivedAt < commit.receivedAt : commit.receivedAt <= icon.receivedAt);
      assert.equal(receivedIcons, 0);
      assert.ok(!evidence.requestLedger.some((r) => r.path === "/favicon.ico"));
      const expected = old || earlyDetach || lateReceipt && !unrelated ? "unknown" : "proved";
      const saved = JSON.parse(JSON.stringify(evidence));
      delete saved.jsDocumentNavigationProof;
      const replay = replayJSReplacement(saved, profile, settings);
      if (earlyDetach) assert.ok(saved.harnessClosedLifecycle.observationFailures.some((r) =>
        r.phase === "page-session-closed" && r.at >= j.boundaries.endedAt));
      if (lateReceipt) {
        const request = unrelated ? "unrelated-redirect" : icon.request;
        assert.equal(j.events.filter((r) => r.event === lateReceipt && r.request === request).length,
          Number(!unrelated && ["Network.requestWillBeSent", "Network.loadingFailed"].includes(lateReceipt)));
        const receipt = evidence.harnessClosedLifecycle.events.slice(j.events.length).find((r) =>
          r.event === lateReceipt && r.request === request);
        assert.ok(receipt?.receivedAt >= j.boundaries.endedAt);
        if (lateReceipt === "Network.requestWillBeSent") assert.equal(receipt.redirectStatus, 302);
        assert.equal(replayJSReplacement({ ...saved, harnessClosedLifecycle: undefined }, profile, settings).outcome, "unknown");
      }
      assertHomeReplay(saved, evidence.jsDocumentNavigationProof, replay, expected);
      assert.equal(reconcileNativeNetwork(saved, false).outcome, expected === "unknown" ? "unknown" : "reconciled");
      if (old) assert.match(replay.reason, /Native-only icon attempt lacks an in-window/);
      else if (lateLandingIcon && lateReceipt) assert.match(replay.reason, /Post-seal network receipt contradicts a pre-wire icon attempt/);
      else if (lateLandingIcon && !lateReceipt) {
        const legacy = structuredClone(saved);
        delete legacy.nativeCleanup.landingIconSettlement;
        assert.match(replayJSReplacement(legacy, profile, settings).reason, /Native-only icon attempt lacks an in-window/);
        const forged = structuredClone(saved);
        forged.nativeCleanup.landingIconSettlement.dispatchReceivedAt = cleanup.landingSettledAt;
        assert.match(replayJSReplacement(forged, profile, settings).reason, /settlement does not match the bounded cancellation/);
        const afterTerminalStart = structuredClone(saved);
        afterTerminalStart.platformLifecycle.boundaries.terminalStartedAt = icon.receivedAt;
        const settlementRefusal = /settlement does not match the bounded cancellation/;
        assert.match(reconcileNativeNetwork(afterTerminalStart, false).reasons.join("; "), settlementRefusal);
        const undrained = structuredClone(saved);
        undrained.platformLifecycle.events = undrained.platformLifecycle.events.filter((r) => r.request !== icon.request || r.event !== terminal.event);
        assert.match(reconcileNativeNetwork(undrained, false).reasons.join("; "), /lacks an ordered terminal receipt/);
        const maxCleanupMs = (cleanup.landingSettledAt + terminal.receivedAt) / 2 - cleanup.navigation.at;
        assert.match(replayJSReplacement(saved, profile, { ...settings, maxCleanupMs }).reason, settlementRefusal);
      } else if (!lateReceipt && !earlyDetach) {
        const missingClose = structuredClone(saved);
        missingClose.harnessClosedLifecycle.observationFailures = [];
        assert.equal(replayJSReplacement(missingClose, profile, settings).outcome, "unknown");
        const earlyDispatch = structuredClone(saved);
        for (const copy of [earlyDispatch.platformLifecycle, earlyDispatch.harnessClosedLifecycle]) {
          const opening = copy.events.find((r) => r.event === "native-clock-sample" && r.phase === "initial-native-clock");
          copy.events.find((r) => r.event === icon.event && r.request === icon.request).at = opening.at;
        }
        assert.equal(replayJSReplacement(earlyDispatch, profile, settings).outcome, "unknown",
          "a native dispatch before the action does not gain ownership from late event delivery");
        const journal = saved.platformLifecycle, end = journal.boundaries.terminalStartedAt, start = cleanup.landingSettledAt;
        assert.ok(start < end);
        const moved = journal.events.filter((e) => e.request === icon.request && [icon.event, terminal.event].includes(e.event));
        assert.equal(moved.length, 2);
        journal.events = journal.events.filter((e) => !moved.includes(e));
        for (let i = 0; i < moved.length; i++) {
          const receivedAt = start + (end - start) * (i + 1) / 3;
          assert.ok(start < receivedAt && receivedAt < end);
          const index = journal.events.findIndex((e) => e.receivedAt > receivedAt);
          assert.ok(index >= 0);
          journal.events.splice(index, 0, { ...moved[i], receivedAt });
        }
        const late = reconcileNativeNetwork(saved, false);
        assert.equal(late.outcome, "unknown");
        assert.ok(late.reasons.some((reason) => reason.includes("in-window action or landing document assignment")));
      }
    });
  } finally {
    await browser?.close();
    server.closeAllConnections();
    await new Promise((resolve) => server.close(resolve));
  }
});

// Test output only. Report receipt chronology only for an unambiguous dispatch.
// Neither the late journal nor the summaries are passed back to the proof.
function refusedRequestChronology(proof, sealed, base, afterSeal) {
  const seal = sealed.boundaries.endedAt;
  const reasons = new Set(proof.reasons);
  const replacement = proof.replacement?.commit.receivedAt;
  const relative = (at, boundary) => !Number.isFinite(at) || !Number.isFinite(boundary) ? "unknown"
    : at < boundary ? "before" : at === boundary ? "at" : "after";
  const rows = [];
  const seen = new Set();
  const receipts = new Map();
  const isResponse = (row) => row.event === "Network.responseReceived";
  const isTerminal = (row) => row.event === "Network.loadingFinished" || row.event === "Network.loadingFailed";
  for (const row of sealed.events) {
    const field = row.event === "Network.requestWillBeSent" ? "dispatch" : isResponse(row) ? "response" : isTerminal(row) ? "terminal" : null;
    if (!field) continue;
    if (!receipts.has(row.request)) receipts.set(row.request, { dispatch: 0, response: [], terminal: [] });
    const state = receipts.get(row.request);
    if (field === "dispatch") state.dispatch++;
    else state[field].push(row);
  }
  const fixtureDigests = new Map([
    ["/before", "initial-document", "Document"], ["/after", "replacement-document", "Document"], ["/favicon.ico", "fixture-icon"],
  ].map(([path, kind, requiredType]) => [createHash("sha256").update(base + path).digest("hex"), { kind, requiredType }]));
  let total = 0;
  const terminalKind = (row) => row ? row.event === "Network.loadingFinished" ? "finished" : "failed" : "missing";
  for (const { dispatch } of proof.requests) {
    const reason = `Request ${dispatch.request} lacks `;
    if (!reasons.has(`${reason}terminal/response evidence`) && !reasons.has(`${reason}an ordered terminal receipt`)) continue;
    if (seen.has(dispatch.request)) continue;
    seen.add(dispatch.request);
    total++;
    if (rows.length === 8) continue;
    const state = receipts.get(dispatch.request);
    const count = state?.dispatch ?? 0;
    if (count !== 1) {
      rows.push({ state: "ambiguous-dispatch", dispatches: count });
      continue;
    }
    const known = fixtureDigests.get(dispatch.urlSha256);
    const fixture = known && (!known.requiredType || known.requiredType === dispatch.type) ? known.kind : "other";
    const type = ["Document", "Image", "Fetch", "XHR", "Script", "Stylesheet", "Other"].includes(dispatch.type) ? dispatch.type : "unrecognized";
    const delivery = (row) => row ? { replacement: relative(row.receivedAt, replacement), seal: relative(row.receivedAt, seal) } : null;
    const matchingResponse = (row) => row && ["request", "frame", "loader", "type"]
      .every((field) => typeof dispatch[field] === "string" && dispatch[field] !== "" && row[field] === dispatch[field]);
    const responseDelivery = (row) => row && !matchingResponse(row) ? "identity-mismatch" : delivery(row);
    const multipleResponses = state.response.length > 1, multipleTerminals = state.terminal.length > 1;
    const response = multipleResponses ? null : state.response[0], terminal = multipleTerminals ? null : state.terminal[0];
    let late = null;
    if (afterSeal) {
      const matching = afterSeal.filter((row) => row.request === dispatch.request && relative(row.receivedAt, seal) === "after");
      const responses = matching.filter(isResponse);
      const terminals = matching.filter(isTerminal);
      const sends = (row) => row.event === "Network.requestWillBeSent" && row.request === dispatch.request;
      const ambiguous = afterSeal.some(sends) || responses.length > 1 || terminals.length > 1;
      late = ambiguous ? { state: "ambiguous" } : responses.length || terminals.length
        ? { state: "same-id-receipt", response: responseDelivery(responses[0]), terminalById: delivery(terminals[0]), terminalKind: terminalKind(terminals[0]) }
        : { state: "not-observed" };
    }
    rows.push({ fixture, type, dispatch: delivery(dispatch), response: multipleResponses ? "ambiguous" : responseDelivery(response),
      terminalById: multipleTerminals ? "ambiguous" : delivery(terminal), terminalKind: multipleTerminals ? "ambiguous" : terminalKind(terminal), late,
      responseOrderFromDispatch: matchingResponse(response) ? relative(response.receivedAt, dispatch.receivedAt) : null,
      terminalOrderFromDispatch: terminal ? relative(terminal.receivedAt, dispatch.receivedAt) : null,
      terminalNativeOrderFromDispatch: terminal ? relative(terminal.at, dispatch.at) : null });
  }
  return { total, rows };
}

async function observeAfterRequestSeal(journal, saved) {
  // Only a refused test waits; do not close the context and create a cancellation.
  const deadline = performance.now() + 200;
  for (let remaining; (remaining = deadline - performance.now()) > 0;) await delay(Math.ceil(remaining));
  return journal.snapshot().events.slice(saved.events.length).filter((event) => event.receivedAt <= deadline);
}

test("refused request chronology is bounded and never reflects native strings", () => {
  const base = "http://127.0.0.1:34567";
  const proof = { replacement: { commit: { receivedAt: 4 } }, requests: [], reasons: [] };
  for (let i = 0; i < 10; i++) {
    const request = `PRIVATE-ID-${i}`;
    const identity = { request, frame: "PRIVATE-FRAME", loader: "PRIVATE-LOADER", type: "PRIVATE-TYPE" };
    proof.requests.push({ dispatch: { ...identity, path: "/PRIVATE-PATH", receivedAt: 3, at: 2 },
      response: { ...identity, event: "Network.responseReceived", receivedAt: 4, mime: "PRIVATE-MIME" },
      terminal: i === 0 ? { request, event: "Network.loadingFailed", errorText: "PRIVATE-ERROR", receivedAt: 6, at: 1 } : null });
    proof.reasons.push(`Request ${request} lacks an ordered terminal receipt`);
  }
  const sealed = { boundaries: { endedAt: 5 }, events: proof.requests.flatMap(({ dispatch, response, terminal }) =>
    [{ ...dispatch, event: "Network.requestWillBeSent" }, response, ...(terminal ? [terminal] : [])]) };
  const chronology = refusedRequestChronology(proof, sealed, base, [
    { request: "PRIVATE-ID-1", event: "Network.loadingFinished", receivedAt: 7 },
    { request: "PRIVATE-ID-2", event: "Network.requestWillBeSent", receivedAt: 6 },
    { request: "PRIVATE-ID-2", event: "Network.loadingFailed", receivedAt: 7 },
  ]);
  assert.equal(chronology.total, 10);
  assert.equal(chronology.rows.length, 8);
  assert.doesNotMatch(JSON.stringify(chronology), /PRIVATE-/);
  assert.deepEqual(chronology.rows[0], { fixture: "other", type: "unrecognized", dispatch: { replacement: "before", seal: "before" },
    response: { replacement: "at", seal: "before" }, terminalById: { replacement: "after", seal: "after" }, terminalKind: "failed",
    late: { state: "not-observed" }, responseOrderFromDispatch: "after", terminalOrderFromDispatch: "after", terminalNativeOrderFromDispatch: "before" });
  assert.equal(chronology.rows[1].terminalKind, "missing");
  assert.equal(chronology.rows[1].terminalById, null);
  assert.deepEqual(chronology.rows[1].late, { state: "same-id-receipt", response: null, terminalById: { replacement: "after", seal: "after" }, terminalKind: "finished" });
  assert.deepEqual(chronology.rows[2].late, { state: "ambiguous" });
});

test("refused request chronology does not pick a redirect hop or label a foreign fixture path", () => {
  const base = "http://127.0.0.1:34567";
  const makeDispatch = (request, address, type) => ({ event: "Network.requestWillBeSent", request, type,
    path: new URL(address).pathname, urlSha256: createHash("sha256").update(address).digest("hex"), receivedAt: 3 });
  const first = makeDispatch("redirect", base + "/before", "Document"), second = makeDispatch("redirect", base + "/after", "Document");
  const external = makeDispatch("external", "https://cdp.invalid/favicon.ico", "Other");
  const local = makeDispatch("local", base + "/favicon.ico", "Other");
  const sealed = { boundaries: { endedAt: 5 }, events: [first, second, external, local] };
  const proof = { requests: [
    { dispatch: first, terminal: { event: "native-redirect", receivedAt: 3 } }, { dispatch: second }, { dispatch: external }, { dispatch: local },
  ], reasons: ["Request redirect lacks an ordered terminal receipt", "Request external lacks terminal/response evidence",
    "Request local lacks terminal/response evidence"] };
  const chronology = refusedRequestChronology(proof, sealed, base, []);
  assert.equal(chronology.total, 3);
  assert.deepEqual(chronology.rows[0], { state: "ambiguous-dispatch", dispatches: 2 });
  assert.deepEqual(chronology.rows.slice(1).map((row) => row.fixture), ["other", "fixture-icon"]);
});

test("refused request chronology distinguishes response identity from a terminal ID match", () => {
  const base = "http://127.0.0.1:34567";
  const identity = { request: "private-request", frame: "private-frame", loader: "private-loader", type: "Document" };
  const dispatch = { ...identity, event: "Network.requestWillBeSent", receivedAt: 3,
    urlSha256: createHash("sha256").update(base + "/after").digest("hex") };
  const response = { ...identity, event: "Network.responseReceived", receivedAt: 4 };
  const late = { ...response, receivedAt: 6 };
  const terminal = { request: identity.request, event: "Network.loadingFinished", receivedAt: 7 };
  const summarize = (sealedResponse, lateResponse) => {
    const proof = { replacement: { commit: { receivedAt: 4 } }, requests: [{ dispatch, response: sealedResponse }],
      reasons: [`Request ${identity.request} lacks an ordered terminal receipt`] };
    const sealed = { boundaries: { endedAt: 5 }, events: [dispatch, sealedResponse] };
    return refusedRequestChronology(proof, sealed, base, [lateResponse, terminal]).rows[0];
  };
  for (const field of ["frame", "loader", "type"]) {
    const row = summarize({ ...response, [field]: "private-mismatch" }, { ...late, [field]: "private-mismatch" });
    assert.equal(row.fixture, "replacement-document");
    assert.equal(row.response, "identity-mismatch", field);
    assert.equal(row.responseOrderFromDispatch, null, field);
    assert.equal(row.late.response, "identity-mismatch", field);
    assert.deepEqual(row.late.terminalById, { replacement: "after", seal: "after" });
    assert.doesNotMatch(JSON.stringify(row), /private-/);
  }
  const matched = summarize(response, late);
  assert.deepEqual(matched.response, { replacement: "at", seal: "before" });
  assert.deepEqual(matched.late.response, { replacement: "after", seal: "after" });
});

test("refused request chronology does not pick from multiple sealed receipts", () => {
  const base = "http://127.0.0.1:34567";
  const identity = { request: "private-request", frame: "private-frame", loader: "private-loader", type: "Document" };
  const dispatch = { ...identity, event: "Network.requestWillBeSent", receivedAt: 3,
    urlSha256: createHash("sha256").update(base + "/after").digest("hex") };
  const response = { ...identity, event: "Network.responseReceived", receivedAt: 4 };
  const otherResponse = { ...response, frame: "private-other-frame", receivedAt: 3.5 };
  const terminal = { request: identity.request, event: "Network.loadingFinished", receivedAt: 5 };
  const firstTerminal = { ...terminal, event: "Network.loadingFailed", receivedAt: 4.5 };
  const summarize = (events, lastTerminal) => {
    const proof = { requests: [{ dispatch, response, terminal: lastTerminal }],
      reasons: [`Request ${identity.request} lacks an ordered terminal receipt`] };
    return refusedRequestChronology(proof, { boundaries: { endedAt: 5 }, events: [dispatch, ...events] }, base, []).rows[0];
  };
  const responses = summarize([otherResponse, response], null);
  assert.equal(responses.fixture, "replacement-document");
  assert.equal(responses.response, "ambiguous");
  assert.equal(responses.responseOrderFromDispatch, null);
  assert.equal(responses.terminalKind, "missing");
  const terminals = summarize([response, firstTerminal, terminal], terminal);
  assert.equal(terminals.terminalById, "ambiguous");
  assert.equal(terminals.terminalKind, "ambiguous");
  assert.equal(terminals.terminalOrderFromDispatch, null);
  assert.equal(terminals.terminalNativeOrderFromDispatch, null);
  assert.doesNotMatch(JSON.stringify([responses, terminals]), /private-/);
});

test("pinned full Chromium accounts for its startup omnibox across a document replacement", { timeout: 30000 }, async (t) => {
  const server = createServer((req, res) => {
    if (req.url === "/favicon.ico") { res.writeHead(204); res.end(); return; }
    res.setHeader("content-type", "text/html");
    res.end("<!doctype html><h1>Apparatus fixture</h1>");
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    ({ browser } = await launchNativeChromium(chromium));
    const base = `http://127.0.0.1:${server.address().port}`;
    let observedStartup = false;
    for (const [javaScriptEnabled, transientWorker] of [[true, false], [false, false], [true, true]]) {
      const context = await browser.newContext({ javaScriptEnabled, serviceWorkers: "block" });
      try {
        await context.addInitScript(installResourceObserver);
        const page = await context.newPage(), cdp = await context.newCDPSession(page);
        const targets = await browser.newBrowserCDPSession();
        const journal = new PlatformLifecycle(cdp, targets, { javaScriptEnabled });
        await journal.enable(); await journal.enableDomains();
        let workerId;
        if (transientWorker) {
          const created = once(targets, "Target.targetCreated");
          await page.evaluate(() => new Promise((resolve, reject) => {
            const script = URL.createObjectURL(new Blob(["postMessage('ready')"], { type: "text/javascript" }));
            const worker = new Worker(script);
            worker.onmessage = () => {
              globalThis.stopFixtureWorker = () => { worker.terminate(); URL.revokeObjectURL(script); };
              resolve();
            };
            worker.onerror = reject;
          }));
          const [{ targetInfo }] = await created;
          assert.equal(targetInfo.type, "worker"); workerId = targetInfo.targetId;
          const destroyed = once(targets, "Target.targetDestroyed");
          await page.evaluate(() => globalThis.stopFixtureWorker());
          assert.equal((await destroyed)[0].targetId, workerId);
        }
        await journal.startObservation(); journal.markApplicationStart();
        const audit = new ResourceAudit(page, cdp, javaScriptEnabled, journal);
        const observe = async (path) => {
          await page.goto(base + path);
          const resources = await audit.checkpoint();
          await journal.recordDocument({ observer: randomUUID(), scope: resources.scope, url: { path }, native: await page.evaluate(nativeDOM) }, resources);
          return resources.realm;
        };
        const realm = await observe("/before"), retiredAt = performance.now();
        await observe("/after");
        await journal.finishObservation({ observationMs: 100, realms: [realm] });
        const saved = JSON.parse(JSON.stringify(journal.snapshot())), options = { realm, retiredAt, observationMs: 100 };
        const startup = saved.events.find((e) => e.event === "Target.targetCreated" && e.type === "browser_ui" && e.context === saved.target.context);
        const workers = replayWorkerAbsence(saved), platform = validatePlatformRetirement(saved, options);
        if (!transientWorker && platform.outcome !== "proved" && refusedRequestChronology(platform, saved, base).total) {
          const afterSeal = await observeAfterRequestSeal(journal, saved);
          const chronology = refusedRequestChronology(platform, saved, base, afterSeal);
          t.diagnostic(`Refused request chronology: ${JSON.stringify(chronology)}`);
        }
        if (startup && startup.startupOmnibox !== true) {
          assert.equal(startup.startupOmnibox, true, JSON.stringify({ uncoveredTargets: uncoveredTargetDiagnostic(saved) }));
        }
        if (transientWorker) {
          const initial = saved.events.findIndex((e) => e.event === "Target.getTargets" && e.phase === "initial");
          assert.ok(saved.events.slice(0, initial).some((e) => e.event === "Target.targetCreated" && e.target === workerId && e.context === saved.target.context));
          assert.ok(saved.events.slice(0, initial).some((e) => e.event === "Target.targetDestroyed" && e.target === workerId));
          assert.ok(saved.events.filter((e) => e.event === "Target.getTargets").every((e) => e.targets.every((t) => t.target !== workerId)));
          assert.ok(workers.blocked.includes("worker-present-proof-missing"));
          assert.equal(platform.outcome, "unknown");
          assert.ok(platform.reasons.some((reason) => reason.includes("lacks complete owned page coverage")));
          continue;
        }
        if (workers.status !== "verified") {
          assert.equal(workers.status, "verified", JSON.stringify({ blocked: workers.blocked,
            uncoveredTargets: workers.blocked.includes("uncovered-native-target-type") ? uncoveredTargetDiagnostic(saved) : undefined }));
        }
        assert.equal(platform.outcome, "proved", platform.reasons.join("; "));
        if (startup) observedStartup = true;

        const startupMutations = [
          ["unidentified browser UI", (j, row, inventories) => { delete row.startupOmnibox; inventories.forEach((t) => { delete t.startupOmnibox; }); }],
          ["missing discovery", (j, row) => { j.events.splice(j.events.indexOf(row), 1); }],
          ["filtered discovery", (j) => { j.events.find((e) => e.event === "Target.setDiscoverTargets").params.filter = []; }],
          ["late discovery", (j, row) => {
            j.events.splice(j.events.indexOf(row), 1);
            row.receivedAt = j.boundaries.applicationStartedAt;
            j.events.splice(j.events.findIndex((e) => e.receivedAt >= row.receivedAt), 0, row);
          }],
          ["creation after acknowledgement on a tied timestamp", (j, row) => {
            j.events.splice(j.events.indexOf(row), 1);
            const ack = j.events.findIndex((e) => e.event === "Target.setDiscoverTargets");
            row.receivedAt = j.events[ack].receivedAt;
            j.events.splice(ack + 1, 0, row);
          }],
          ["acknowledgement after initial inventory on a tied timestamp", (j) => {
            const [ack] = j.events.splice(j.events.findIndex((e) => e.event === "Target.setDiscoverTargets"), 1);
            const initial = j.events.findIndex((e) => e.event === "Target.getTargets" && e.phase === "initial");
            ack.receivedAt = j.events[initial].receivedAt = j.events[initial].startedAt;
            j.events.splice(initial + 1, 0, ack);
          }],
          ["changed identity", (j, row, inventories) => { inventories[1].target = "replacement-ui"; }],
          ["app opener", (j, row) => { row.opener = j.target.target; }],
          ["same-ID change", (j, row) => { j.events.splice(j.events.indexOf(row) + 1, 0, { ...row, event: "Target.targetInfoChanged" }); }],
          ...["browser_ui", "page", "service_worker"].map((type) => [`additional ${type}`, (j, row) => {
            const initial = j.events.find((e) => e.phase === "initial" && e.event === "Target.getTargets");
            initial.targets.push({ target: "extra-target", context: row.context, type });
          }]),
        ];
        for (const [name, change] of [
          ...(startup ? startupMutations : []),
          ["destruction with no creation between discovery and initial inventory", (j) => {
            const i = j.events.findIndex((e) => e.event === "Target.setDiscoverTargets");
            j.events.splice(i + 1, 0, { event: "Target.targetDestroyed", receivedAt: j.events[i].receivedAt, target: "never-discovered" });
          }],
          ["change with no creation between inventories", (j) => {
            const i = j.events.findIndex((e) => e.event === "Target.getTargets" && e.phase === "initial");
            const receivedAt = j.events[i].receivedAt, target = "never-discovered";
            j.events.splice(i + 1, 0,
              { event: "Target.targetInfoChanged", receivedAt, target, context: "other-context", type: "page" },
              { event: "Target.targetDestroyed", receivedAt, target });
          }],
          ...["Page.frameNavigated", "Runtime.executionContextCreated"].flatMap((event) =>
            ["tied terminal inventory", "at the seal"].map((when) => [`${event} after ${when}`, (j) => {
              const i = j.events.findIndex((e) => e.event === "Target.getTargets" && e.phase === "terminal");
              const row = { event, frame: "unobserved-child", receivedAt: when === "at the seal" ? j.boundaries.endedAt : j.events[i].receivedAt };
              if (when === "at the seal") j.events.push(row); else j.events.splice(i + 1, 0, row);
            }])),
          ["owned page destroyed after terminal inventory but before seal", (j) => {
            const terminal = j.events.findLast((e) => e.event === "Target.getTargets" && e.phase === "terminal");
            assert.ok(terminal.receivedAt < j.boundaries.endedAt);
            j.events.push({ event: "Target.targetDestroyed", receivedAt: j.boundaries.endedAt, target: j.target.target });
          }],
          ...[null, "never-discovered"].map((target) => [`unmatched destruction before seal (${target})`, (j) => {
            j.events.push({ event: "Target.targetDestroyed", receivedAt: j.boundaries.endedAt, target });
          }]),
        ]) {
          const copy = structuredClone(saved), row = copy.events.find((e) => e.event === "Target.targetCreated" && e.target === startup?.target);
          const inventories = copy.events.filter((e) => e.event === "Target.getTargets").map((e) => e.targets.find((t) => t.target === row?.target));
          change(copy, row, inventories);
          assert.equal(replayWorkerAbsence(copy).status, "blocked", name);
          assert.equal(validatePlatformRetirement(copy, options).outcome, "unknown", name);
        }
        const afterSeal = structuredClone(saved);
        afterSeal.events.push({ event: "Target.targetDestroyed", receivedAt: afterSeal.boundaries.endedAt + 1, target: afterSeal.target.target });
        assert.equal(replayWorkerAbsence(afterSeal).status, "verified", "teardown after sealing is not a workload event");
        assert.equal(validatePlatformRetirement(afterSeal, options).outcome, "proved", "teardown after sealing is not a workload event");
      } finally { await context.close(); }
    }
    assert.ok(observedStartup, "at least one real worker-free context must expose the Chromium startup omnibox");
  } finally { await browser?.close(); server.close(); }
});

test("filtered full Chromium discovery cannot hide a real application worker", { timeout: 30000 }, async () => {
  const { browser } = await launchNativeChromium(chromium);
  try {
    const page = await browser.newPage(), cdp = await page.context().newCDPSession(page);
    const witness = await browser.newBrowserCDPSession();
    const { targetInfo } = await cdp.send("Target.getTargetInfo");
    await page.evaluate(() => new Promise((resolve, reject) => {
      const worker = new Worker(URL.createObjectURL(new Blob(["postMessage('ready')"], { type: "text/javascript" })));
      globalThis.workerUnderTest = worker;
      worker.onmessage = resolve; worker.onerror = reject;
    }));
    const workers = async () => (await witness.send("Target.getTargets")).targetInfos.filter((t) =>
      t.browserContextId === targetInfo.browserContextId && t.type === "worker").map((t) => t.targetId);
    const before = await workers();
    assert.equal(before.length, 1);
    for (const popupVisible of [true, false]) {
      const targets = await browser.newBrowserCDPSession(), pageSession = await page.context().newCDPSession(page);
      try {
        const excluded = popupVisible ? ["worker"] : ["worker", "browser_ui"];
        const filter = [...excluded.map((type) => ({ type, exclude: true })), {}];
        const send = targets.send.bind(targets);
        targets.send = (method, params) => send(method, method === "Target.setDiscoverTargets" ? Object.assign(params, { filter }) : params);
        const journal = new PlatformLifecycle(pageSession, targets, { javaScriptEnabled: true });
        await journal.enable(); await journal.enableDomains(); await journal.startObservation(); journal.markApplicationStart();
        await journal.finishObservation({ observationMs: 25, realms: [] });
        const saved = journal.snapshot();
        assert.deepEqual(await workers(), before);
        const inventories = saved.events.filter((e) => e.event === "Target.getTargets");
        assert.equal(inventories.length, 2);
        assert.ok(inventories.every((e) => e.targets.some((t) => t.startupOmnibox) === popupVisible
          && e.targets.every((t) => t.target !== before[0])));
        assert.equal(replayWorkerAbsence(saved).status, "blocked", `popup visible: ${popupVisible}`);
      } finally { await targets.detach(); await pageSession.detach(); }
    }
  } finally { await browser.close(); }
});

test("real no-JS document replacement proves only platform retirement and journals parser failures", { timeout: 30000 }, async (t) => {
  const wasmPath = "/page.wasm?secret=WASM-CANARY";
  let wasmGate;
  const server = createServer((req, res) => {
    if (req.url === "/r1") { res.writeHead(302, { location: "/r2" }); res.end(); }
    else if (req.url === "/r2") { res.writeHead(307, { location: "/before?secret=SECRET" }); res.end(); }
    else if (req.url === "/site.css") { res.setHeader("content-type", "text/css"); res.end("body{color:black}"); }
    else if (req.url === "/module.js") { res.setHeader("content-type", "text/javascript"); res.end('throw new Error("must not execute")'); }
    else if (req.url === wasmPath) {
      const gate = wasmGate;
      if (!gate || ++gate.served !== 1) { res.destroy(); return; }
      res.writeHead(200, { "content-type": "application/wasm", "cache-control": "no-store" });
      res.flushHeaders();
      gate.promise.then((observed) => {
        if (observed && !res.destroyed) res.end(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]));
        else res.destroy();
      });
    }
    else {
      res.setHeader("content-type", "text/html");
      if (req.url.startsWith("/before?")) res.setHeader("Link", "</site.css>; rel=preload; as=style; nopush, </alternate?token=HEADER-CANARY>; rel=alternate");
      res.end('<!doctype html><html lang="en-US"><head><link rel="icon" href="data:,"><link rel="stylesheet" href="/site.css"><link rel="modulepreload" href="/module.js"><link rel="preload" as="fetch" type="application/wasm" href="/page.wasm?secret=WASM-CANARY" crossorigin></head><body>Actual native document</body></html>');
    }
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser, journal;
  try {
    browser = await chromium.launch({ headless: true, args: ["--enable-automation"] });
    const context = await browser.newContext({ javaScriptEnabled: false, serviceWorkers: "block" });
    await context.addInitScript(installResourceObserver);
    try {
      const page = await context.newPage(), cdp = await context.newCDPSession(page);
      journal = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: false });
      await journal.enable(); await journal.enableDomains(); await journal.startObservation();
      journal.markApplicationStart();
      const audit = new ResourceAudit(page, cdp, false, journal), base = `http://127.0.0.1:${server.address().port}`;
      // Keep the real fixture body incomplete until the journal has seen its request's actual
      // ExtraInfo. Chromium can deliver that event on either side of the dispatch event.
      const navigate = async (label, path) => {
        const gate = { ...Promise.withResolvers(), served: 0 };
        const terminal = Promise.withResolvers();
        const seen = new Set();
        let id;
        const dispatch = (e) => {
          if (e.request.url !== base + wasmPath) return;
          id = e.requestId;
          if (seen.has(id)) gate.resolve(true);
        };
        const extra = (e) => {
          seen.add(e.requestId);
          if (e.requestId === id) gate.resolve(true);
        };
        const finished = (e) => { if (e.requestId === id) terminal.resolve(true); };
        cdp.on("Network.requestWillBeSent", dispatch);
        cdp.on("Network.requestWillBeSentExtraInfo", extra);
        cdp.on("Network.loadingFinished", finished);
        wasmGate = gate;
        const timer = setTimeout(() => { gate.resolve(false); terminal.resolve(false); }, 8000);
        try {
          const [observed, completed] = await Promise.all([gate.promise, terminal.promise, page.goto(base + path, { timeout: 10000 })]);
          assert.deepEqual({ dispatch: id !== undefined, extraInfo: observed, finished: completed, served: gate.served },
            { dispatch: true, extraInfo: true, finished: true, served: 1 }, `Wasm fixture request did not complete in ${label}`);
        } finally {
          clearTimeout(timer); gate.resolve(false); terminal.resolve(false); wasmGate = undefined;
          cdp.off("Network.requestWillBeSent", dispatch);
          cdp.off("Network.requestWillBeSentExtraInfo", extra);
          cdp.off("Network.loadingFinished", finished);
        }
      };
      const observe = async () => {
        const resources = await audit.checkpoint();
        await journal.recordDocument({ observer: randomUUID(), scope: resources.scope, url: { path: new URL(page.url()).pathname }, native: await page.evaluate(nativeDOM) }, resources);
        return resources;
      };
      await navigate("first navigation", "/r1"); const before = await observe(), retiredAt = performance.now();
      await navigate("second navigation", "/after"); await observe();
      await journal.finishObservation({ observationMs: 25, realms: [before.realm] });
      const snapshot = journal.snapshot(), options = { realm: before.realm, retiredAt, observationMs: 25 }, original = JSON.stringify(snapshot);
      for (const doc of snapshot.documents) {
        assert.deepEqual(doc.preloads.map((p) => p.path), ["/module.js", "/page.wasm"]);
        assert.ok(doc.assets.some((a) => a.type === "Stylesheet" && a.path === "/site.css"));
      }
      assert.ok(!snapshot.events.some((e) => e.event === "Network.requestWillBeSent" && e.path === "/favicon.ico"));
      const proof = validatePlatformRetirement(snapshot, options);
      assert.equal(proof.outcome, "proved", JSON.stringify(proof.reasons));
      assert.deepEqual(refusedRequestChronology(proof, snapshot, base), { total: 0, rows: [] });
      const unsealedRequest = structuredClone(snapshot);
      const landingRequest = proof.requests.find(({ dispatch }) => dispatch.path === "/after" && dispatch.type === "Document");
      assert.equal(landingRequest.terminal.event, "Network.loadingFinished");
      unsealedRequest.events = unsealedRequest.events.filter((e) => e.request !== landingRequest.dispatch.request || e.event !== landingRequest.terminal.event);
      const refused = validatePlatformRetirement(unsealedRequest, options);
      assert.equal(refused.outcome, "unknown");
      assert.ok(refused.reasons.some((reason) => reason.endsWith("lacks terminal/response evidence")));
      assert.ok(refused.reasons.some((reason) => reason.endsWith("lacks an ordered terminal receipt")));
      const chronology = refusedRequestChronology(refused, unsealedRequest, base, []);
      assert.equal(chronology.total, 1);
      const [{ dispatch, response, responseOrderFromDispatch, ...kind }] = chronology.rows;
      assert.deepEqual(kind, { fixture: "replacement-document", type: "Document", terminalById: null,
        terminalKind: "missing", late: { state: "not-observed" }, terminalOrderFromDispatch: null, terminalNativeOrderFromDispatch: null });
      // Deliver one fixture terminal through the same CDP listener after the original seal.
      // It is not part of the genuine Chromium receipt used by the positive control.
      setImmediate(() => cdp.emit("Network.loadingFinished", { requestId: landingRequest.dispatch.request, timestamp: landingRequest.terminal.at }));
      const tail = await observeAfterRequestSeal(journal, snapshot);
      const late = tail.find((row) => row.event === "Network.loadingFinished" && row.request === landingRequest.dispatch.request);
      assert.ok(late?.receivedAt > snapshot.boundaries.endedAt);
      const withTardyTerminal = structuredClone(unsealedRequest);
      withTardyTerminal.events.push(late);
      const stillRefused = validatePlatformRetirement(withTardyTerminal, options);
      assert.equal(stillRefused.outcome, "unknown");
      assert.deepEqual(stillRefused.reasons, refused.reasons);
      assert.deepEqual(refusedRequestChronology(stillRefused, unsealedRequest, base, tail).rows,
        [{ ...chronology.rows[0], late: { state: "same-id-receipt", response: null, terminalKind: "finished",
          terminalById: { replacement: "after", seal: "after" } } }]);
      assert.match(responseOrderFromDispatch, /^(after|at)$/);
      for (const receipt of [dispatch, response]) {
        assert.match(receipt.replacement, /^(before|at)$/);
        assert.equal(receipt.seal, "before");
      }
      assert.ok(snapshot.events.every((row) => row.startupOmnibox !== true && !row.targets?.some((target) => target.startupOmnibox === true)));
      const unidentified = structuredClone(snapshot);
      const earlier = unidentified.events.findIndex((e) => e.event === "Target.getTargets" && e.phase === "initial");
      const receivedAt = unidentified.events[earlier + 1].receivedAt;
      unidentified.events.splice(earlier + 1, 0,
        { event: "Target.targetCreated", type: "worker", context: unidentified.target.context, target: null, receivedAt },
        { event: "Target.targetDestroyed", target: null, receivedAt });
      assert.equal(replayWorkerAbsence(unidentified).status, "blocked");
      assert.equal(validatePlatformRetirement(unidentified, options).outcome, "unknown", "missing target identity is not a proved startup popup");
      assert.equal(proof.binding.realm, before.realm); assert.notEqual(proof.binding.loader, proof.replacement.binding.loader);
      assert.ok(proof.nativeFailures.length > 0, "Native blocked preloads stay failed receipts");
      assert.ok(proof.requests.some((r) => r.terminal.event === "Network.loadingFailed"));
      assert.equal(Object.hasOwn(proof, "owned"), false); assert.equal(Object.hasOwn(proof, "dom"), false);
      const classified = classifyNoJSRequests(snapshot);
      if (classified.outcome !== "classified") {
        assert.fail(`No-JS fixture did not classify; Wasm receipts: ${JSON.stringify(wasmFixtureReceipts(snapshot, classified))}`);
      }
      const wasm = classified.requests.filter((r) => r.dispatch.path === "/page.wasm");
      assert.equal(wasm.length, 2);
      assert.ok(wasm.every((r) => r.dispatch.type === "Other" && r.dispatch.initiator.type === "parser"
        && r.classification === "parser-asset" && r.response.mime === "application/wasm" && r.proof.wasmPreload.path === "/page.wasm"));
      const intactReceipts = wasmFixtureReceipts(snapshot, classified);
      for (const receipt of intactReceipts) {
        assert.ok(receipt.documentBinding && receipt.exactDeclaration && receipt.responseMimeWasm && receipt.responseStatus200
          && receipt.extraInfoRows === 1 && receipt.nonSpeculativePurpose && receipt.responseClockAgrees
          && receipt.extraInfoReceivedByTerminal && receipt.wasClassifiedAsWasm, JSON.stringify(receipt));
      }
      const erasedWasm = structuredClone(snapshot), wasmId = wasm[0].dispatch.request;
      erasedWasm.events = erasedWasm.events.filter((event) => event.request !== wasmId);
      const erased = classifyNoJSRequests(erasedWasm);
      assert.equal(erased.outcome, "unknown");
      assert.ok(erased.reasons.includes("Observed Wasm preload lacks a matched non-speculative native request"));
      const erasedReceipts = wasmFixtureReceipts(erasedWasm, erased);
      assert.deepEqual(erasedReceipts.map((r) => r.dispatches).sort(), [0, 1]);
      const embellished = structuredClone(snapshot);
      const declared = embellished.documents.find((doc) => doc.loader === wasm[0].dispatch.loader).preloads.find((p) => p.urlSha256 === wasm[0].dispatch.urlSha256);
      declared.rel += " RELTOKENCANARY"; declared.unknown = "SAVEDKEYCANARY";
      const derived = classifyNoJSRequests(embellished).requests.find((r) => r.dispatch.request === wasmId);
      assert.deepEqual(derived.proof.wasmPreload, { path: "/page.wasm", urlSha256: wasm[0].dispatch.urlSha256 });
      for (const [name, alter] of [
        ["missing declaration", (decl, doc) => { doc.preloads = doc.preloads.filter((p) => p !== decl); }],
        ["ambiguous declaration", (decl, doc) => { doc.preloads.push(decl); }],
        ["uppercase duplicate", (decl, doc) => { doc.preloads.push({ ...decl, rel: "PRELOAD" }); }],
        ["multi-token duplicate", (decl, doc) => { doc.preloads.push({ ...decl, rel: "noop\tpreload" }); }],
        ["conditional declaration", (decl) => { decl.unconditional = false; }],
        ["cross-origin declaration", (decl) => { decl.sameOrigin = false; }],
        ["changed declaration URL", (decl) => { decl.urlSha256 = "0".repeat(64); }],
        ["different destination", (decl) => { decl.as = "image"; }],
        ["different initiator", (decl, doc, request) => { request.initiator.type = "script"; }],
        ["redirect arrival", (decl, doc, request) => { request.redirectStatus = 302; }],
        ["contradictory redirect arrival", (decl, doc, request) => { request.redirectHasExtraInfo = true; request.redirectResponse = { status: 302 }; }],
        ["application fetch", (decl, doc, request, response) => { request.type = response.type = "Fetch"; }],
        ["unavailable response", (decl, doc, request, response) => { response.status = 404; }],
        ["different media type", (decl, doc, request, response) => { response.mime = "application/octet-stream"; }],
      ]) {
        const copy = structuredClone(snapshot);
        const request = copy.events.find((row) => row.event === "Network.requestWillBeSent" && row.request === wasm[0].dispatch.request);
        const response = copy.events.find((row) => row.event === "Network.responseReceived" && row.request === request.request);
        const doc = copy.documents.find((row) => row.loader === request.loader), decl = doc.preloads.find((p) => p.urlSha256 === request.urlSha256);
        alter(decl, doc, request, response);
        const replay = classifyNoJSRequests(copy);
        assert.equal(replay.outcome, "unknown", name);
        assert.notEqual(replay.requests.find((r) => r.dispatch.request === request.request)?.classification, "parser-asset", name);
      }
      for (const [field, expected, alter] of [
        ["extraInfoRows", 0, (j, i) => { j.events.splice(i, 1); }],
        ["nonSpeculativePurpose", false, (j, i) => { j.events[i].noSpeculativePurpose = false; }],
        ["responseClockAgrees", false, (j, i) => { j.events[i].at -= 0.01; }],
        ["extraInfoRows", 2, (j, i) => { j.events.splice(i, 0, { ...j.events[i] }); }],
        ["extraInfoReceivedByTerminal", false, (j, i, terminal) => { j.events[i].receivedAt = terminal.receivedAt + 1; }],
      ]) {
        const copy = structuredClone(snapshot);
        const i = copy.events.findIndex((r) => r.event === "Network.requestWillBeSentExtraInfo" && r.request === wasmId);
        assert.ok(i >= 0);
        alter(copy, i, wasm[0].terminal);
        const replay = classifyNoJSRequests(copy);
        assert.equal(replay.requests.find((r) => r.dispatch.request === wasmId).classification, "unknown");
        const receipts = wasmFixtureReceipts(copy, replay);
        const affected = receipts.find((row) => `/${row.fixture}` === wasm[0].dispatch.document.path);
        assert.equal(affected[field], expected, field);
      }
      const privateMime = structuredClone(snapshot);
      privateMime.events.find((r) => r.event === "Network.responseReceived" && r.request === wasmId).mime = "PRIVATE-MIME-CANARY";
      const mimeReceipts = wasmFixtureReceipts(privateMime, classifyNoJSRequests(privateMime));
      assert.equal(mimeReceipts.filter((row) => row.responseMimeWasm === false).length, 1);
      assert.ok(!JSON.stringify(mimeReceipts).includes("PRIVATE-MIME-CANARY"), "diagnostic must never echo observed MIME");
      assert.deepEqual(classified.requests.filter((r) => r.terminal?.event === "native-redirect").map((r) => [r.dispatch.path, r.terminal.status]), [["/r1", 302], ["/r2", 307]]);
      const headerStyle = classified.requests.find((r) => r.dispatch.path === "/site.css" && r.dispatch.document.path === "/before");
      assert.equal(headerStyle?.dispatch.initiator.type, "other");
      assert.equal(headerStyle.classification, "parser-asset");
      assert.equal(headerStyle.proof.stylesheetHeaderPreload, true);
      assert.ok(classified.requests.some((r) => r.classification === "parser-asset" && r.dispatch.path === "/site.css" && r.dispatch.document.path === "/after"));
      assert.ok(classified.requests.some((r) => r.classification === "intentionally-disabled-preload" && r.dispatch.path === "/module.js" && r.terminal.event === "Network.loadingFailed"));
      assert.equal(JSON.stringify(snapshot), original); assert.ok(!original.includes("SECRET")); assert.ok(!original.includes("HEADER-CANARY"));
      assert.ok(!original.includes("WASM-CANARY"));

      for (const [label, alter] of [
        ["missing header", (doc) => { delete doc.stylePreloadSha256; }],
        ["different stylesheet", (doc) => { doc.stylePreloadSha256 = ["0".repeat(64)]; }],
        ["ambiguous header digest", (doc) => { doc.stylePreloadSha256.push(...doc.stylePreloadSha256); }],
        ["wrong frame", (doc) => { doc.frame = "unrelated"; }],
        ["different native response URL", (doc) => { doc.stylePreloadDocumentSha256 = "a".repeat(64); }],
        ["missing native response URL", (doc) => { delete doc.stylePreloadDocumentSha256; }],
        ["response timestamp after CSS dispatch", (doc, css) => { doc.at = css.at + 0.01; }],
        ["wrong stylesheet media type", (doc, css, j) => { j.events.find((row) => row.event === "Network.responseReceived" && row.request === css.request).mime = "text/plain"; }],
        ["stylesheet absent from DOM", (doc, css, j) => { j.documents.find((row) => row.loader === css.loader).assets = []; }],
      ]) {
        const altered = structuredClone(snapshot);
        const css = altered.events.find((e) => e.event === "Network.requestWillBeSent" && e.request === headerStyle.dispatch.request);
        const doc = altered.events.find((e) => e.event === "Network.responseReceived" && e.type === "Document" && e.loader === css.loader);
        alter(doc, css, altered);
        const replay = classifyNoJSRequests(altered);
        assert.equal(replay.outcome, "unknown", label);
        assert.notEqual(replay.requests.find((r) => r.dispatch.request === css.request)?.classification, "parser-asset", label);
      }

      const cssIds = new Set(snapshot.events.filter((e) => e.event === "Network.requestWillBeSent" && e.type === "Stylesheet").map((e) => e.request));
      const deletionProbes = [
        ["orphan-redirect", (j) => { j.events = j.events.filter((e) => !(e.event === "Network.requestWillBeSent" && e.path === "/r1")); }],
        ["missing-middle-redirect", (j) => { j.events = j.events.filter((e) => !(e.event === "Network.requestWillBeSent" && e.path === "/r2")); }],
        ["backwards-native-redirect", (j) => { j.events.find((e) => e.event === "Network.requestWillBeSent" && e.path === "/r2").at = 0; }],
        ["response-after-native-terminal", (j) => {
          const response = j.events.find((e) => e.event === "Network.responseReceived" && e.type === "Stylesheet");
          response.at = j.events.find((e) => e.event === "Network.loadingFinished" && e.request === response.request).at + 100;
        }],
        ["empty-commits", (j) => { j.events = j.events.filter((e) => e.event !== "Page.frameNavigated"); }],
        ["missing-css-dispatches", (j) => { j.events = j.events.filter((e) => !e.event.startsWith("Network.") || !cssIds.has(e.request)); }],
        ["null-document-method", (j) => { j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.type === "Document").forEach((e) => { e.method = null; }); }],
      ].map(([name, mutate]) => {
        const altered = structuredClone(snapshot); mutate(altered);
        return { name, retirement: validatePlatformRetirement(altered, options).outcome, noJS: classifyNoJSRequests(altered).outcome };
      });
      t.diagnostic(JSON.stringify({ intact: { retirement: proof.outcome, noJS: classified.outcome }, deletionProbes }));
      for (const row of deletionProbes) {
        assert.equal(row.retirement, "unknown", row.name);
        assert.equal(row.noJS, "unknown", row.name);
      }
      const missingMiddle = structuredClone(snapshot);
      missingMiddle.events = missingMiddle.events.filter((e) => !(e.event === "Network.requestWillBeSent" && e.path === "/r2"));
      for (const changed of [validatePlatformRetirement(missingMiddle, options), classifyNoJSRequests(missingMiddle)]) {
        assert.equal(changed.requests.find((r) => r.dispatch.path === "/r1").terminal, null, "A missing hop cannot invent the preceding URL's redirect outcome");
      }
      for (const [name, mutate] of [
        ["missing redirect response", (j) => { delete j.events.find((e) => e.path === "/r2").redirectResponse; }],
        ["missing predecessor URL hash", (j) => { delete j.events.find((e) => e.path === "/r1").urlSha256; }],
        ["changed predecessor response URL", (j) => { j.events.find((e) => e.path === "/r2").redirectResponse.urlSha256 = "0".repeat(64); }],
        ["changed predecessor response path", (j) => { j.events.find((e) => e.path === "/r2").redirectResponse.path = "/different"; }],
        ["changed predecessor response status", (j) => { j.events.find((e) => e.path === "/r2").redirectResponse.status = 307; }],
        ["missing redirect timing", (j) => { j.events.find((e) => e.path === "/r2").redirectResponse.timing = null; }],
        ["redirect headers after continuation", (j) => { j.events.find((e) => e.path === "/r2").redirectResponse.timing.receiveHeadersEnd += 100000; }],
        ["response headers after transfer finish", (j) => { j.events.find((e) => e.event === "Network.responseReceived").timing.receiveHeadersEnd += 100000; }],
        ["missing response timing", (j) => { delete j.events.find((e) => e.event === "Network.responseReceived").timing; }],
        ["missing native clock samples", (j) => { j.events = j.events.filter((e) => e.event !== "native-clock-sample"); }],
        ["missing initial native clock", (j) => { j.events = j.events.filter((e) => e.phase !== "initial-native-clock"); }],
        ["missing terminal native clock", (j) => { j.events = j.events.filter((e) => e.phase !== "terminal-native-clock"); }],
        ["invalid native clock", (j) => { j.events.find((e) => e.event === "native-clock-sample").at = null; }],
        ["native finish before dispatch", (j) => { j.events.find((e) => e.event === "Network.loadingFinished").at = 0; }],
      ]) {
        const altered = structuredClone(snapshot); mutate(altered);
        assert.equal(validatePlatformRetirement(altered, options).outcome, "unknown", name);
        assert.equal(classifyNoJSRequests(altered).outcome, "unknown", name);
      }
      for (const field of ["request", "frame", "loader", "type", "method", "scheme", "path", "document", "sameDocumentOrigin", "initiator", "at", "receivedAt", "redirectStatus"]) {
        const altered = structuredClone(snapshot);
        altered.events.find((e) => e.event === "Network.requestWillBeSent")[field] = null;
        // A null redirect status is a real non-redirect receipt; remove it instead.
        if (field === "redirectStatus") delete altered.events.find((e) => e.event === "Network.requestWillBeSent").redirectStatus;
        assert.equal(validatePlatformRetirement(altered, options).outcome, "unknown", `mandatory dispatch ${field}`);
        assert.equal(classifyNoJSRequests(altered).outcome, "unknown", `mandatory parser dispatch ${field}`);
      }
      for (const [event, fields] of [
        ["Network.responseReceived", ["request", "frame", "loader", "type", "status", "at", "receivedAt", "hasCsp", "mime"]],
        ["Network.loadingFinished", ["request", "at", "receivedAt"]],
        ["Network.loadingFailed", ["request", "at", "receivedAt", "canceled", "errorText"]],
        ["Page.frameNavigated", ["frame", "loader", "scheme", "path", "navigationType", "receivedAt"]],
      ]) for (const field of fields) {
        const altered = structuredClone(snapshot); altered.events.find((e) => e.event === event)[field] = null;
        assert.equal(validatePlatformRetirement(altered, options).outcome, "unknown", `${event} ${field}`);
        assert.equal(classifyNoJSRequests(altered).outcome, "unknown", `parser ${event} ${field}`);
      }
      for (const mutate of [
        (j) => { j.documents = []; },
        (j) => { j.documents = {}; },
        (j) => { j.documents[0].assets = [null]; },
        (j) => { j.documents[0].preloads = [null]; },
        (j) => { j.documents[0].observedAt = null; },
        (j) => { j.documents[0].path = "/unobserved"; },
        (j) => { j.events = j.events.filter((e) => !e.event.startsWith("Network.") && e.event !== "Page.frameNavigated"); j.documents = []; },
        (j) => { j.events.find((e) => e.event === "Network.requestWillBeSent" && e.redirectStatus).loader = "unmatched"; },
      ]) {
        const altered = structuredClone(snapshot); mutate(altered);
        assert.equal(validatePlatformRetirement(altered, options).outcome, "unknown");
        assert.equal(classifyNoJSRequests(altered).outcome, "unknown");
      }

      for (const remove of [
        (e) => e.event.startsWith("Network."),
        (e) => e.event === "Network.responseReceived" && e.type !== "Document",
        (e) => e.event.startsWith("Network.") && e.request === snapshot.events.find((r) => r.event === "Network.requestWillBeSent" && r.type === "Document").request,
      ]) {
        const reduced = structuredClone(snapshot); reduced.events = reduced.events.filter((e) => !remove(e));
        assert.equal(validatePlatformRetirement(reduced, options).outcome, "unknown", "Committed HTTP loaders require native network coverage");
        assert.equal(classifyNoJSRequests(reduced).outcome, "unknown", "Missing native request/response coverage cannot classify as empty success");
      }

      // A malformed reduced journal must not classify documents merely because
      // no remaining asset happens to expose their missing response receipts.
      const documentsOnly = structuredClone(snapshot), ids = new Set(snapshot.events.filter((e) => e.event === "Network.requestWillBeSent" && e.type === "Document").map((e) => e.request));
      documentsOnly.events = documentsOnly.events.filter((e) => !e.event.startsWith("Network.") || ids.has(e.request));
      documentsOnly.events = documentsOnly.events.filter((e) => e.event !== "Network.responseReceived");
      const missingResponses = classifyNoJSRequests(documentsOnly);
      assert.equal(missingResponses.outcome, "unknown", "Document success requires its own native response, independent of assets");
      for (const row of missingResponses.requests) assert.equal(row.classification, row.terminal?.event === "native-redirect" ? "document" : "unknown");

      const mutations = [
        (j) => { j.schema = "native-browser-platform-lifetimes/v1"; },
        (j) => { j.target.context = null; },
        (j) => { j.coverage.runtime = false; },
        (j) => { j.coverage.pageNetwork = false; },
        (j) => { j.coverage.browserTargetDiscovery = false; },
        (j) => { j.observationFailures.push({ phase: "targets-session-closed" }); },
        (j) => { j.boundaries.startedAt = j.boundaries.applicationStartedAt + 1; },
        (j) => { j.boundaries.terminalStartedAt = j.boundaries.endedAt; },
        (j) => { j.events = j.events.filter((e) => e.phase !== "initial"); },
        (j) => { j.events = j.events.filter((e) => e.phase !== "terminal"); },
        (j) => { j.events.find((e) => e.phase === "initial").observedContexts = []; },
        (j) => { j.events.find((e) => e.phase === "terminal").observedContexts = []; },
        (j) => { j.events = j.events.filter((e) => e.event !== "domain-enabled"); },
        (j) => { j.events.find((e) => e.phase === "terminal").targets = []; },
        ...["worker", "shared_worker", "service_worker"].map((type) => (j) => { j.events.find((e) => e.phase === "initial").targets.push({ target: "unowned-worker", context: j.target.context, type }); }),
        (j) => { j.events.find((e) => e.phase === "initial").targets.push({ target: "unknown-service-worker", context: null, type: "service_worker" }); },
        (j) => { j.events.find((e) => e.phase === "initial").targets.push({ target: "other-page", context: j.target.context, type: "page" }); },
        (j) => { j.realms = j.realms.filter((r) => r.realm !== before.realm); },
        (j) => { j.realms.push(j.realms.find((r) => r.realm === before.realm)); },
        (j) => { j.realms.find((r) => r.realm === before.realm).uniqueId = "not-observed"; },
        (j) => { j.events = j.events.filter((e) => !["Runtime.executionContextDestroyed", "Runtime.executionContextsCleared"].includes(e.event)); },
        (j) => { j.events.filter((e) => e.event === "Page.frameNavigated").forEach((e) => { e.navigationType = "BackForwardCacheRestore"; }); },
        (j) => { j.events.find((e) => e.event === "unique-context-read-probe").error = "Session closed"; },
        (j) => { j.events.find((e) => e.event === "unique-context-read-probe").finishedAt = j.boundaries.endedAt + 1; },
        (j) => { j.events.find((e) => e.event === "unique-context-read-probe").timeoutMs = 1001; },
        (j) => { j.events = j.events.filter((e) => e.event !== "Network.loadingFinished"); },
        (j) => { j.events = j.events.filter((e) => e.event !== "Network.loadingFailed"); },
        (j) => { j.events.find((e) => e.event === "Network.requestWillBeSent" && e.redirectStatus).redirectStatus = 200; },
        (j) => { j.events.find((e) => e.event === "Network.requestWillBeSent").frame = null; },
      ];
      for (const [index, mutate] of mutations.entries()) {
        const altered = structuredClone(snapshot); mutate(altered);
        assert.notEqual(validatePlatformRetirement(altered, options).outcome, "proved", `hostile platform journal ${index}`);
      }
      const live = structuredClone(snapshot); live.events.find((e) => e.event === "unique-context-read-probe").outcome = "still-executable";
      assert.equal(validatePlatformRetirement(live, options).outcome, "failed");
      const parserMutations = [
        (j) => { j.coverage.pageFrames = false; },
        (j) => { j.events = j.events.filter((e) => e.event !== "domain-enabled" || e.domain !== "Network"); },
        (j) => { j.contextConfiguration.javaScriptEnabled = true; },
        (j) => { j.documents = []; },
        (j) => { j.documents.forEach((d) => { d.preloads = []; }); },
        (j) => { j.documents.forEach((d) => { d.hasMetaCsp = true; }); },
        (j) => { j.events.filter((e) => e.event === "Network.responseReceived").forEach((e) => { e.hasCsp = true; }); },
        (j) => { j.events.filter((e) => e.event === "Network.responseReceived" && e.type === "Document").forEach((e) => { e.frame = "unmatched-frame"; }); },
        (j) => { j.events.filter((e) => e.event === "Network.responseReceived" && e.type === "Document").forEach((e) => { e.status = null; }); },
        (j) => { j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.type !== "Document").forEach((e) => { e.initiator.type = "script"; }); },
        (j) => { j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.type !== "Document").forEach((e) => { e.sameDocumentOrigin = false; }); },
        (j) => { j.events.filter((e) => e.event === "Network.loadingFailed").forEach((e) => { e.blockedReason = null; e.errorText = "net::ERR_ABORTED"; }); },
      ];
      for (const [index, mutate] of parserMutations.entries()) {
        const altered = structuredClone(snapshot); mutate(altered);
        assert.equal(classifyNoJSRequests(altered).outcome, "unknown", `hostile parser journal ${index}`);
      }
      await context.close();
      assert.equal(validatePlatformRetirement(journal.snapshot(), options).outcome, "unknown", "Harness closure cannot supply platform retirement proof");
    } finally { await context.close(); }
  } finally {
    if (journal) await journal.close(); if (browser) await browser.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

// A test log only: the production classifier owns the verdict. Report fixed
// observations for the two loopback fixtures, never rows or their saved values.
function wasmFixtureReceipts(snapshot, classified) {
  return [["before", "/before"], ["after", "/after"]].map(([fixture, path]) => {
    const docs = snapshot.documents.filter((doc) => doc.path === path);
    const [doc] = docs;
    const requests = classified.requests.filter(({ dispatch: r }) => r.path === "/page.wasm"
      && (r.document?.path === path || doc && r.frame === doc.frame && r.loader === doc.loader));
    const summary = { fixture, documentObservations: docs.length, dispatches: requests.length };
    if (docs.length !== 1 || requests.length !== 1) return summary;
    const [{ dispatch: r, response, terminal, proof }] = requests;
    const relation = (p) => p.rel.toLowerCase().split(/[\t\n\f\r ]+/);
    const links = doc.preloads.filter((p) => p.path === r.path && p.urlSha256 === r.urlSha256 && p.sameOrigin === true
      && relation(p).some((token) => token === "preload" || token === "prefetch"));
    const extra = snapshot.events.filter((event) => event.event === "Network.requestWillBeSentExtraInfo" && event.request === r.request);
    const single = extra.length === 1 ? extra[0] : undefined;
    return {
      ...summary,
      documentBinding: Boolean(proof && r.frame === doc.frame && r.loader === doc.loader
        && r.document?.urlSha256 === doc.identityObservation?.documentSha256),
      parserInitiator: r.initiator?.type === "parser" && r.initiator.sameDocumentOrigin === true
        && r.initiator.path === doc.path && r.initiator.urlSha256 === doc.identityObservation?.documentSha256,
      matchedLinks: links.length,
      exactDeclaration: links.length === 1 && links[0].as === "fetch" && links[0].unconditional === true
        && !relation(links[0]).includes("prefetch"),
      responseMimeWasm: response?.mime === "application/wasm",
      responseStatus200: response?.status === 200,
      loadingFinished: terminal?.event === "Network.loadingFinished",
      extraInfoRows: extra.length,
      nonSpeculativePurpose: single?.noSpeculativePurpose === true,
      responseClockAgrees: Number.isFinite(single?.at) && single.at === response?.timing?.requestTime,
      extraInfoReceivedByTerminal: Number.isFinite(single?.receivedAt) && single.receivedAt <= terminal?.receivedAt,
      wasClassifiedAsWasm: Boolean(proof?.wasmPreload),
    };
  });
}

test("same-URL redirect dispatches and query-distinct parser assets retain independent coverage", { timeout: 30000 }, async (t) => {
  let loops = 0, browser;
  const wasmPurposes = [];
  const server = createServer((req, res) => {
    if (req.url === "/loop") { res.writeHead(302, { location: ++loops === 1 ? "/loop" : "/before" }); res.end(); return; }
    if (req.url.startsWith("/site.css")) { res.setHeader("content-type", "text/css"); res.end("body{color:black}"); return; }
    if (["/prefetched.wasm", "/asset.wasm"].includes(req.url)) {
      wasmPurposes.push([req.url, req.headers["sec-purpose"] ?? null]);
      res.setHeader("content-type", "application/wasm"); res.end(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0])); return;
    }
    res.setHeader("content-type", "text/html");
    if (req.url === "/prefetch") {
      res.end('<!doctype html><link rel="preload" as="fetch" media="not all" href="/prefetched.wasm" crossorigin><link rel="prefetch" href="/prefetched.wasm"><p>Prefetch is not preload</p>');
      return;
    }
    if (req.url === "/prefetch-before-base") {
      res.end('<!doctype html><link rel="prefetch" href="asset.wasm" crossorigin><base href="/other/"><link rel="preload" as="fetch" href="/asset.wasm" crossorigin><p>Late base does not change the dispatched URL</p>');
      return;
    }
    res.end(`<!doctype html><html><head>${req.url.startsWith("/query")
      ? '<link rel="stylesheet" href="/site.css?one=SECRET_ONE"><link rel="stylesheet" href="/site.css?two=SECRET_TWO"><link rel="stylesheet" href="/site.css?one=SECRET_ONE">'
      : '<link rel="stylesheet" href="/site.css">'}</head><body>Observed native document</body></html>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  try {
    browser = await chromium.launch({ headless: true, args: ["--enable-automation"] });
    const outcomes = [];
    for (const kind of ["same-url-redirect", "query-assets", "prefetch", "prefetch-before-base"]) {
      const context = await browser.newContext({ javaScriptEnabled: false, serviceWorkers: "block" });
      let journal;
      try {
        await context.addInitScript(installResourceObserver);
        const page = await context.newPage(), cdp = await context.newCDPSession(page);
        journal = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: false });
        await journal.enable(); await journal.enableDomains(); await journal.startObservation(); journal.markApplicationStart();
        const audit = new ResourceAudit(page, cdp, false, journal), base = `http://127.0.0.1:${server.address().port}`;
        const observe = async () => {
          const resources = await audit.checkpoint();
          await journal.recordDocument({ observer: randomUUID(), scope: resources.scope, url: { path: new URL(page.url()).pathname }, native: await page.evaluate(nativeDOM) }, resources);
          return resources;
        };
        if (kind === "prefetch") {
          const [response] = await Promise.all([page.waitForResponse(base + "/prefetched.wasm"), page.goto(base + "/prefetch")]);
          assert.equal(await response.finished(), null);
        } else if (kind === "prefetch-before-base") {
          const fetched = [];
          page.on("response", (response) => { if (response.url() === base + "/asset.wasm") fetched.push(response); });
          await page.goto(base + "/prefetch-before-base");
          await page.waitForLoadState("networkidle");
          assert.equal(fetched.length, 2);
          await Promise.all(fetched.map((response) => response.finished()));
        } else await page.goto(base + (kind === "same-url-redirect" ? "/loop" : "/query-before"));
        const before = await observe(), retiredAt = performance.now();
        await page.goto(base + (kind === "query-assets" ? "/query-after" : "/after")); await observe();
        await journal.finishObservation({ observationMs: 25, realms: [before.realm] });
        const snapshot = journal.snapshot(), options = { realm: before.realm, retiredAt, observationMs: 25 };
        if (kind === "prefetch") {
          const replay = classifyNoJSRequests(snapshot);
          const request = replay.requests.find((row) => row.dispatch.path === "/prefetched.wasm");
          assert.deepEqual(wasmPurposes, [["/prefetched.wasm", "prefetch"]]);
          assert.equal(request?.terminal?.event, "Network.loadingFinished");
          assert.equal(request?.classification, "unknown", "The inactive preload did not issue the prefetched request");
          assert.equal(replay.outcome, "unknown");
          continue;
        }
        if (kind === "prefetch-before-base") {
          const replay = classifyNoJSRequests(snapshot);
          const pair = replay.requests.filter((r) => r.dispatch.path === "/asset.wasm");
          assert.ok(snapshot.documents.some((doc) => doc.preloads.some((p) => p.rel === "prefetch" && p.path === "/other/asset.wasm")));
          assert.deepEqual(wasmPurposes.filter(([path]) => path === "/asset.wasm").map(([, purpose]) => purpose ?? "preload").sort(), ["prefetch", "preload"]);
          assert.deepEqual(pair.map((r) => r.classification).sort(), ["parser-asset", "unknown"]);
          assert.equal(replay.outcome, "unknown");
          continue;
        }
        const intact = { retirement: validatePlatformRetirement(snapshot, options).outcome, noJS: classifyNoJSRequests(snapshot).outcome };
        const reduced = structuredClone(snapshot);
        if (kind === "same-url-redirect") {
          const hops = reduced.events.filter((e) => e.event === "Network.requestWillBeSent" && e.path === "/loop");
          assert.equal(hops.length, 2); assert.equal(hops[0].urlSha256, hops[1].urlSha256);
          reduced.events.splice(reduced.events.indexOf(hops[1]), 1);
          const extra = snapshot.events.filter((e) => e.event === "Network.requestWillBeSentExtraInfo" && e.request === hops[0].request);
          assert.equal(extra.length, 3); assert.equal(new Set(extra.map((e) => e.at)).size, 3);
          for (const mutate of [
            (j) => { j.events = j.events.filter((e) => e.event !== "Network.requestWillBeSentExtraInfo"); },
            (j) => { j.events.find((e) => e.event === "Network.requestWillBeSentExtraInfo").at = null; },
            (j) => { j.events.find((e) => e.event === "Network.requestWillBeSent" && e.redirectStatus).redirectHasExtraInfo = false; },
            (j) => {
              const middle = j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.path === "/loop")[1];
              const connect = j.events.filter((e) => e.event === "Network.requestWillBeSentExtraInfo" && e.request === middle.request)[1];
              j.events = j.events.filter((e) => e !== middle && e !== connect);
            },
          ]) {
            const altered = structuredClone(snapshot); mutate(altered);
            assert.equal(validatePlatformRetirement(altered, options).outcome, "unknown"); assert.equal(classifyNoJSRequests(altered).outcome, "unknown");
          }
          assert.equal(validatePlatformRetirement(reduced, options).requests.find((r) => r.dispatch.path === "/loop").terminal, null, "Ambiguous same-URL hops cannot supply a fabricated predecessor terminal");
        } else {
          const css = reduced.events.filter((e) => e.event === "Network.requestWillBeSent" && e.type === "Stylesheet" && e.loader === reduced.realms.find((r) => r.realm === before.realm).loader);
          assert.equal(css.length, 2); assert.equal(css[0].path, css[1].path); assert.notEqual(css[0].urlSha256, css[1].urlSha256);
          const declarations = snapshot.documents.find((d) => d.realm === before.realm).assets;
          assert.equal(declarations.length, 3); assert.equal(new Set(declarations.map((a) => a.urlSha256)).size, 2, "Only exact-URL duplicate declarations can coalesce");
          reduced.events = reduced.events.filter((e) => !e.event.startsWith("Network.") || e.request !== css[1].request);
        }
        for (const mutate of [
          (j) => { delete j.documents[0].assets[0].urlSha256; },
          (j) => { delete j.documents[0].identityObservation; },
          (j) => {
            j.documents.forEach((d) => { delete d.identityObservation; d.assets.forEach((a) => { delete a.urlSha256; }); });
            j.events.filter((e) => e.event === "Network.requestWillBeSent").forEach((e) => { delete e.document.urlSha256; delete e.initiator.urlSha256; });
          },
          (j) => { j.documents[0].identityObservation.uniqueId = "unmatched-realm"; },
          (j) => { j.documents[0].identityObservation.finishedAt = j.boundaries.endedAt + 1; },
          (j) => { j.realms = {}; },
        ]) {
          const altered = structuredClone(snapshot); mutate(altered);
          assert.equal(validatePlatformRetirement(altered, options).outcome, "unknown"); assert.equal(classifyNoJSRequests(altered).outcome, "unknown");
        }
        const missing = { retirement: validatePlatformRetirement(reduced, options).outcome, noJS: classifyNoJSRequests(reduced).outcome };
        outcomes.push({ kind, intact, missing });
        assert.ok(!JSON.stringify(snapshot).includes("SECRET_"), "Query secrets must never enter retained native observations");
      } finally { if (journal) await journal.close(); await context.close(); }
    }
    t.diagnostic(JSON.stringify(outcomes));
    for (const row of outcomes) { assert.deepEqual(row.intact, { retirement: "proved", noJS: "classified" }); assert.deepEqual(row.missing, { retirement: "unknown", noJS: "unknown" }, row.kind); }
  } finally { if (browser) await browser.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
});
