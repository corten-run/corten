// Apparatus tests: actual Chromium/CDP receipts, not contender qualification.
import test from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { createHash, randomUUID } from "node:crypto";
import { once, EventEmitter } from "node:events";
import { chromium } from "@playwright/test";
import { hotwireHiddenClockRegistration, hotwireHomeTimers, hotwireObserverSha256, hotwireRegistrationSet, hotwireTurboStartupFrames, nativeNetworkRequests, PlatformLifecycle, validatePlatformRetirement } from "./lifecycle.mjs";
import { performance } from "node:perf_hooks";
import { hotwireResourceObserverSource, installResourceObserver, ResourceAudit } from "./resources.mjs";
import { nativeDOM, observeNetwork } from "./observe.mjs";
import { reconcileNativeNetwork } from "./ledger.mjs";
import { replayPeerApplicability, replayWorkerAbsence } from "./native-lifetimes.mjs";
import { launchNativeChromium } from "./run.mjs";
import { requireMarkedHomeAtSeal } from "./document-navigation.mjs";

test("Next marked Home refuses a native same-document excursion before seal", { timeout: 15000 }, async (t) => {
  const server = createServer((_req, res) => {
    res.setHeader("content-type", "text/html");
    res.end("<!doctype html><main>Home</main>");
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const browser = await chromium.launch();
  t.after(() => browser.close());
  const origin = `http://127.0.0.1:${server.address().port}`, url = origin + "/?marketplace-cleanup=1";
  for (const detour of [false, true]) {
    const context = await browser.newContext({ serviceWorkers: "block" });
    try {
      await context.addInitScript(installResourceObserver);
      const page = await context.newPage(), cdp = await context.newCDPSession(page);
      const journal = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(),
        { javaScriptEnabled: true, nextDocumentResources: true, replacementHome: true });
      await journal.enable(); await journal.enableDomains(); await journal.startObservation(); journal.markApplicationStart();
      const audit = new ResourceAudit(page, cdp, true, journal);
      await page.goto(origin + "/marketplace/en-US/item_1");
      await page.goto(url);
      const { realm } = await audit.checkpoint();
      const landing = journal.events.find((r) => r.event === "Network.requestWillBeSent" && r.type === "Document"
        && r.urlSha256 === createHash("sha256").update(url).digest("hex"));
      const binding = journal.realms.get(realm);
      assert.equal(landing?.replacementHome, true);
      assert.ok(binding);
      if (detour) {
        const observed = [];
        cdp.on("Page.navigatedWithinDocument", (row) => observed.push(row.url));
        await page.evaluate(() => {
          const home = location.href;
          history.replaceState(null, "", "/away");
          history.replaceState(null, "", home);
        });
        assert.deepEqual(observed, [origin + "/away", url]);
      }
      const saved = await journal.finishObservation({ observationMs: 10 });
      assert.equal(page.url(), url);
      if (detour) assert.throws(() => requireMarkedHomeAtSeal(saved, binding, landing, "next-pages"), /Next marked Home did not remain/);
      else assert.doesNotThrow(() => requireMarkedHomeAtSeal(saved, binding, landing, "next-pages"));
    } finally { await context.close(); }
  }
});

test("target discovery records only its acknowledged native command boundary", async () => {
  const page = new EventEmitter(), targets = new EventEmitter(), calls = [];
  page.send = async () => ({ targetInfo: { targetId: "page", browserContextId: "context", type: "page" } });
  targets.send = async (method, params) => { calls.push({ method, params }); return {}; };
  const journal = new PlatformLifecycle(page, targets);
  const before = performance.now(); await journal.enable(); const after = performance.now();
  const receipts = journal.snapshot().events.filter((e) => e.event === "Target.setDiscoverTargets");
  assert.equal(receipts.length, 1);
  assert.deepEqual(calls, [{ method: "Browser.getBrowserCommandLine", params: undefined },
    { method: "Target.setDiscoverTargets", params: { discover: true } }]);
  assert.deepEqual(receipts[0].params, { discover: true }); assert.deepEqual(receipts[0].result, {});
  assert.ok(before <= receipts[0].startedAt && receipts[0].startedAt <= receipts[0].receivedAt && receipts[0].receivedAt <= after);
  assert.equal(journal.snapshot().coverage.browserTargetDiscovery, true);
  targets.send = async () => { throw new Error("native discovery failed"); };
  const failed = new PlatformLifecycle(page, targets);
  await assert.rejects(failed.enable(), /native discovery failed/);
  assert.equal(failed.snapshot().coverage.browserTargetDiscovery, false);
  assert.equal(failed.snapshot().events.some((e) => e.event === "Target.setDiscoverTargets"), false);
  assert.equal(failed.snapshot().observationFailures.at(-1)?.phase, "target-discovery");
});

test("the startup cache observation records only the required setting", async (t) => {
  const disable = "--disable-back-forward-cache";
  for (const [name, args, expected] of [
    ["disable switch", [disable, "--unrelated=not-evidence"], true],
    ["missing switch", ["--unrelated=not-evidence"], false],
    ["positional value", ["--", disable], false],
    ["enabling switch", [disable, "--enable-back-forward-cache"], false],
    ["enabling feature", [disable, "--enable-features=Other,BackForwardCache"], false],
    ["enabling trial", [disable, "--enable-features=BackForwardCache<Trial"], false],
    ["enabling feature parameters", [disable, "--enable-features=*BackForwardCache:param/value"], false],
    ["unrelated feature", [disable, "--enable-features=BackForwardCacheMetrics"], true],
    ["unavailable command", null, undefined],
  ]) await t.test(name, async () => {
    const page = new EventEmitter(), targets = new EventEmitter();
    page.send = async () => ({ targetInfo: { targetId: "page", browserContextId: "context", type: "page" }, metrics: [] });
    targets.send = async (method) => {
      if (method === "Target.setDiscoverTargets") return {};
      if (method === "Target.getTargets") return { targetInfos: [] };
      if (method === "Browser.getBrowserCommandLine" && args) return { arguments: ["not-evidence", ...args] };
      throw new Error("not-evidence");
    };
    const journal = new PlatformLifecycle(page, targets);
    await journal.enable(); await journal.startObservation();
    const saved = journal.snapshot(), row = saved.events.find((e) => e.event === "browser-bfcache-policy");
    assert.equal(row?.disabled, expected);
    if (row) assert.deepEqual(row, { event: "browser-bfcache-policy", target: "page", context: "context",
      startedAt: row.startedAt, receivedAt: row.receivedAt, disabled: expected });
    assert.doesNotMatch(JSON.stringify(saved), /not-evidence|--/);
  });
});

test("Hotwire Home records exact prefetch evidence and a bounded history address", async () => {
  for (const enabled of [false, true]) {
    const page = new EventEmitter();
    page.send = async () => ({ targetInfo: { targetId: "page", type: "page" } });
    const journal = new PlatformLifecycle(page, null, { javaScriptEnabled: true, ...(enabled ? { hotwireHome: true } : {}) });
    await journal.enable();
    page.emit("Page.frameNavigated", { frame: { id: "page", loaderId: "loader", url: "http://127.0.0.1:8080/marketplace/en-US/item_1" } });
    page.emit("Page.navigatedWithinDocument", { frameId: "page", navigationType: "historyApi", url: "http://127.0.0.1:8080/?secret=never-store-this" });
    page.emit("Page.navigatedWithinDocument", { frameId: "page", navigationType: "historyApi", url: "http://127.0.0.1:8080/" });
    page.emit("Page.navigatedWithinDocument", { frameId: "foreign", navigationType: "historyApi", url: "http://127.0.0.1:8080/" });
    for (const [requestId, headers] of [
      ["first", { Accept: "text/html" }],
      ["second", { "X-Sec-Purpose": "prefetch", Cookie: "never-store-this" }],
      ["third", { "X-Sec-Purpose": "prefetch", "x-sec-purpose": "never-store-this" }],
      ["fourth", { "x-sec-purpose": "never-store-this" }],
      ["fifth", null],
    ]) page.emit("Network.requestWillBeSentExtraInfo", { requestId, headers, connectTiming: { requestTime: 1 } });
    const { events } = journal.snapshot();
    const history = events.filter((e) => e.event === "Page.navigatedWithinDocument");
    assert.deepEqual(history.map(({ frame, loader, path, urlSha256 }) => [frame, loader, path, urlSha256]), enabled ? [
      ["page", "loader", null, null], ["page", "loader", "/", createHash("sha256").update("http://127.0.0.1:8080/").digest("hex")],
    ] : []);
    assert.deepEqual(events.filter((e) => e.event === "Network.requestWillBeSentExtraInfo").map((e) => e.turboPurpose), enabled
      ? ["absent", "prefetch", "unavailable", "unavailable", "unavailable"] : Array(5).fill(undefined));
    assert.ok(!JSON.stringify(events).includes("never-store-this"));
  }
});

test("Nuxt records a main-frame history event even when its private URL cannot be retained", async () => {
  const page = new EventEmitter();
  page.send = async () => ({ targetInfo: { targetId: "page", type: "page" } });
  const journal = new PlatformLifecycle(page, null, { javaScriptEnabled: true, nuxtDocumentResources: true });
  await journal.enable();
  page.emit("Page.frameNavigated", { frame: { id: "page", loaderId: "loader", url: "http://127.0.0.1:8080/" } });
  page.emit("Page.navigatedWithinDocument", { frameId: "unrelated", navigationType: "historyApi", url: "http://127.0.0.1:8080/" });
  page.emit("Page.navigatedWithinDocument", { frameId: "page", navigationType: "historyApi", url: "http://127.0.0.1:8080/?secret=never-store-this" });
  const recorded = journal.snapshot().events.filter((e) => e.event === "Page.navigatedWithinDocument");
  assert.deepEqual(recorded.map(({ frame, loader, navigationType, path, urlSha256 }) => [frame, loader, navigationType, path, urlSha256]),
    [["page", "loader", "historyApi", null, null]]);
  assert.ok(!JSON.stringify(recorded).includes("never-store-this"));
});

test("Hotwire retains private registrations from the pinned module startup, not a later restart", () => {
  const script = { scriptId: "turbo", isModule: true, hasSourceURL: false, url: "http://127.0.0.1:8080/assets/turbo.min-9fd88cd5.js",
    hash: "a804016a11b9c74e12a034fd8db8f5b3672c34f886d08bb801c91688e21bea7f" };
  const frame = ([lineNumber, columnNumber], scriptId = "turbo") => ({ scriptId, lineNumber, columnNumber });
  for (const column of [17429, 17509, 17589]) {
    const sites = [[18, column], [18, 17117], [18, 33224], [18, 40053], [27, 82]], callers = sites.map((s) => frame(s));
    assert.deepEqual(hotwireTurboStartupFrames(script, callers, "document"), sites);
    assert.equal(hotwireTurboStartupFrames(script, callers.slice(0, 4), "document"), null);
    assert.equal(hotwireTurboStartupFrames(script, [...callers.slice(0, 4), frame([0, 122], "other")], "document"), null);
    assert.equal(hotwireTurboStartupFrames(script, [...callers, frame([0, 122], "other")], "document"), null);
    assert.equal(hotwireTurboStartupFrames(script, callers, "window"), null);
    assert.equal(hotwireTurboStartupFrames({ ...script, url: script.url + "?duplicate" }, callers, "document"), null);
    assert.equal(hotwireTurboStartupFrames({ ...script, hash: "0".repeat(64) }, callers, "document"), null);
    assert.equal(hotwireTurboStartupFrames({ ...script, hasSourceURL: true }, callers, "document"), null);
  }
  assert.deepEqual(hotwireTurboStartupFrames(script, [frame([27, 2347])], "window"), [[27, 2347]]);
  assert.equal(hotwireTurboStartupFrames(script, [frame([27, 2347])], "document"), null);
});

test("Hotwire Home waits out only the pinned prefetch, hidden render and refresh clocks", () => {
  const clock = { kind: "timers", documentTarget: [1, 1, "one-shot-clock"],
    source: ["at Window.<anonymous>", "at putLater (/assets/turbo.min-9fd88cd5.js:5:12070)"] };
  const sample = { at: 140, unattributed: { timers: 1 }, unattributedDetails: [clock] };
  assert.deepEqual(hotwireHomeTimers(sample), { count: 1, hidden: null, prefetchReleaseAt: 240 });
  const hidden = { ...clock, source: [clock.source[0], "    at /assets/turbo.min-9fd88cd5.js:5:2741"] };
  const refresh = { kind: "timers", source: [clock.source[0], "at Re.refresh (/assets/turbo.min-9fd88cd5.js:19:1288)"] };
  assert.deepEqual(hotwireHomeTimers({ ...sample, unattributed: { timers: 2 }, unattributedDetails: [hidden, refresh] }),
    { count: 2, hidden, prefetchReleaseAt: null });
  assert.equal(hotwireHomeTimers({ ...sample, unattributedDetails: [{ ...hidden, documentTarget: [null, null, "one-shot-clock"] }] }), null);
  assert.equal(hotwireHomeTimers({ ...sample, unattributedDetails: [{ ...hidden,
    source: [hidden.source[0], hidden.source[1].replace("/assets", "https://other.test/assets")] }] }), null);
  assert.equal(hotwireHomeTimers({ ...sample, unattributedDetails: [{ ...clock, documentTarget: null }] }), null);
  assert.equal(hotwireHomeTimers({ ...sample, unattributed: { timers: 2 }, unattributedDetails: [clock, clock] }), null);
  assert.equal(hotwireHomeTimers({ ...sample, unattributedDetails: [{ ...clock,
    source: [clock.source[0], clock.source[1].replace(":12070", ":12071")] }] }), null);
});

test("Hotwire hidden clock must use the verified Turbo module's zero-delay call site", () => {
  const body = "a804016a11b9c74e12a034fd8db8f5b3672c34f886d08bb801c91688e21bea7f";
  const url = createHash("sha256").update("http://127.0.0.1:46001/assets/turbo.min-9fd88cd5.js").digest("hex");
  const verified = { modules: new Map([[body, url]]), ids: new Map([[30, ["listeners", 6]]]) };
  const hidden = { documentTarget: [31, 7, "one-shot-clock"] };
  const receipt = { observerSha256: hotwireObserverSha256, registrations: [["timers", ...hidden.documentTarget, 4, 2740, url, body]] };
  const check = (detail, native, other = []) => hotwireHiddenClockRegistration(detail, native, verified, [detail, ...other]);
  assert.equal(check(hidden, receipt), true);
  for (const [i, wrong] of [[1, 32], [2, 8], [4, 5], [5, 12069], [6, "0".repeat(64)], [7, "1".repeat(64)]]) {
    const changed = structuredClone(receipt); changed.registrations[0][i] = wrong;
    assert.equal(check(hidden, changed), false);
  }
  for (const [i, duplicate] of [[0, 30], [1, 6]]) {
    const rebound = structuredClone(hidden), native = structuredClone(receipt);
    rebound.documentTarget[i] = native.registrations[0][i + 1] = duplicate;
    assert.equal(check(rebound, native), false);
  }
  assert.equal(check(hidden, receipt, [{ documentTarget: [32, 7, "one-shot-clock"] }]), false);
  assert.equal(check(hidden, null), false);
});

test("Hotwire replay binds every registration to its exact owner or module startup", () => {
  assert.equal(createHash("sha256").update(hotwireResourceObserverSource).digest("hex"), hotwireObserverSha256);
  const turbo = "a804016a11b9c74e12a034fd8db8f5b3672c34f886d08bb801c91688e21bea7f";
  const stimulus = "65673dff8b9041eb1d415c9648f261b64e59031f8dab3fb9ed60b820a10058eb";
  const site = [[0, 1, 18, 21959], [1, 2, 18, 22024], [2, 2, 18, 13812], [3, 3, 4, 21485], [5, 2, 4, 21485],
    [7, 1, 4, 17614], [9, 2, 18, 22756], [10, 2, 18, 24176], [11, 3, 4, 20410], [12, 1, 4, 20463],
    [13, 1, 4, 20521], [14, 3, 4, 17614], [16, 2, 18, 15384], [17, 3, 3, 5707]];
  const targets = [null, "document", "window", "document-element"];
  const startup = [17429, 17509, 17589].map((column, i) =>
    [100 + i, [[18, column], [18, 17117], [18, 33224], [18, 40053], [27, 82]]]);
  startup.push([103, [[27, 2347]]]);
  const row = (id, target, line, column) => [id === 18 ? "subscriptions" : "listeners", id, target, targets[target], line, column,
    (id === 18 ? "2" : "1").repeat(64), id === 18 ? stimulus : turbo];
  const registrations = [...site.map(([role, ...fields]) => row(role + 1, ...fields)),
    ...startup.map(([id, [[line, column]]]) => row(id, id === 103 ? 2 : 1, line, column))];
  const sample = { unattributed: { subscriptions: 1, listeners: 17, connections: 0, timers: 0, pendingTasks: 0 }, unsupported: [],
    unattributedDetails: registrations.map(([kind, ...fields]) => ({ kind, documentTarget: fields.slice(0, 3) })),
    hotwireOwnerClaims: site.map(([role]) => [role + 1, role]) };
  const receipt = { registrations, startup };
  const proved = hotwireRegistrationSet(sample, receipt, false);
  assert.equal(proved?.ids.size, 18);
  assert.equal(proved.modules.size, 2);
  for (const change of [
    (s) => { s.hotwireOwnerClaims[0][0] = 999; },
    (s) => { s.hotwireOwnerClaims[0][1] = s.hotwireOwnerClaims[1][1]; },
    (s) => { s.unattributed.pendingTasks = 1; },
    (_, r) => { r.startup[0][1].pop(); },
    (_, r) => { r.registrations[0][5]++; },
    (_, r) => { r.registrations[0][7] = stimulus; },
    (s, r) => { r.registrations[0][2] = 2; s.unattributedDetails[0].documentTarget[1] = 2; },
  ]) {
    const s = structuredClone(sample), r = structuredClone(receipt);
    change(s, r);
    assert.equal(hotwireRegistrationSet(s, r, false), null);
  }
  assert.equal(hotwireRegistrationSet(sample, receipt, true), null);
});

for (const [description, intermediate] of [
  ["history receipt retains the original native loader without inventing a GET", null],
  ["refuses an intervening pathname change", "/marketplace/en-US/item_2"],
  ["refuses an intervening query change", "/marketplace/en-US/item_1?extra=1"],
]) test(`Leptos Home ${description}`, { timeout: 15000 }, async () => {
  const server = createServer((req, res) => {
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><header><a href="/">Home</a></header><article class="marketplace" id="old">Item</article><script>
      document.querySelector('a').onclick = (event) => {
        event.preventDefault();
        history.pushState({}, '', event.currentTarget.href);
        document.querySelector('article').replaceWith(document.createElement('main'));
      };
    </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const context = await browser.newContext({ serviceWorkers: "block" });
    await context.addInitScript(installResourceObserver);
    const page = await context.newPage(), cdp = await context.newCDPSession(page);
    const journal = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: true, leptosHome: true });
    const network = observeNetwork(page);
    await journal.enable(); network.attachCDP(cdp, journal);
    await journal.enableDomains(); await journal.startObservation(); journal.markApplicationStart();
    const audit = new ResourceAudit(page, cdp, true, journal);
    const origin = `http://127.0.0.1:${server.address().port}`;
    await page.goto(origin + "/marketplace/en-US/item_1");
    const parser = async (sample) => ({ observer: `parser-${sample.observer}`, scope: sample.scope,
      url: { path: new URL(page.url()).pathname }, native: await page.evaluate(nativeDOM) });
    const old = await audit.checkpoint(), openingDOM = await parser(old);
    await journal.recordDocument(openingDOM, old);
    if (intermediate) {
      const intervening = once(cdp, "Page.navigatedWithinDocument");
      await page.evaluate((to) => history.pushState({}, "", to), intermediate);
      const [change] = await intervening;
      assert.equal(change.url, origin + intermediate);
      assert.equal(change.navigationType, "historyApi");
      assert.equal(await page.locator("#old").count(), 1);
    }
    const before = journal.frames.get(journal.target.target), observed = once(cdp, "Page.navigatedWithinDocument");
    const cleanup = await audit.cleanup({ timeoutMs: 5000, observationMs: 25, network, runtimeErrors: [] });
    assert.equal(cleanup.outcome, "observed", cleanup.failures.join("; "));
    const { before: preClick, after: home, navigation: { at: clickedAt } } = cleanup;
    assert.equal(preClick.scope, old.scope);
    assert.equal(preClick.document.path, new URL(intermediate ?? old.document.path, origin).pathname);
    const [row] = await observed;
    assert.equal(row.navigationType, "historyApi");
    assert.equal(await page.locator("#old").count(), 0);
    assert.equal(journal.frames.get(journal.target.target), before);
    assert.equal(journal.events.some((r) => r.event === "Network.requestWillBeSent" && r.path === "/"), false);
    const receipts = journal.events.filter((r) => r.event === "Page.navigatedWithinDocument");
    assert.equal(receipts.length, intermediate ? 2 : 1);
    const { receivedAt, ...receipt } = receipts.at(-1);
    assert.ok(receivedAt > before.receivedAt);
    assert.deepEqual(receipt, { event: "Page.navigatedWithinDocument", path: "/", scheme: "http:",
      urlSha256: createHash("sha256").update(origin + "/").digest("hex"), frame: before.frame, loader: before.loader,
      navigationType: "historyApi" });
    assert.equal(home.realm, old.realm); assert.notEqual(home.scope, old.scope);
    const terminal = await audit.checkpoint();
    await journal.recordDocument(await parser(terminal), terminal, { clickedAt, seenAt: home.at });
    await network.drain();
    const snapshot = await journal.finishObservation({ observationMs: 25 });
    const evidence = { architecture: "leptos", environment: { js: true }, platformLifecycle: snapshot,
      steps: [{ dom: openingDOM, resources: old }],
      harnessClosedLifecycle: structuredClone(snapshot), requestLedger: network.rows, nativeCleanup: cleanup };
    const replay = reconcileNativeNetwork(evidence);
    const workers = replayWorkerAbsence(snapshot);
    assert.equal(workers.status, "verified", workers.blocked.join("; "));
    const peer = replayPeerApplicability(snapshot, workers, replay);
    if (intermediate) {
      assert.ok(snapshot.documents[0].observedAt < receipts[0].receivedAt && receipts[0].receivedAt < clickedAt);
      assert.deepEqual({ native: nativeNetworkRequests(snapshot).historyHomes.length, network: replay.outcome, peer: peer.status },
        { native: 0, network: "unknown", peer: "blocked" });
      assert.deepEqual(replay.reasons, ["Leptos Home has no bound same-document history observation"]);
      for (const frame of [undefined, "unrelated-frame"]) {
        const altered = structuredClone(evidence);
        for (const journal of [altered.platformLifecycle, altered.harnessClosedLifecycle]) {
          const detour = journal.events.find((e) => e.event === "Page.navigatedWithinDocument" && e.receivedAt < clickedAt);
          assert.ok(detour);
          if (frame === undefined) delete detour.frame;
          else detour.frame = frame;
        }
        const network = reconcileNativeNetwork(altered);
        assert.equal(network.outcome, "unknown", `intervening history with frame ${frame ?? "missing"}`);
        const alteredWorkers = replayWorkerAbsence(altered.platformLifecycle);
        assert.equal(alteredWorkers.status, "verified");
        assert.equal(replayPeerApplicability(altered.platformLifecycle, alteredWorkers, network).status, "blocked");
      }
      return;
    }
    assert.deepEqual(nativeNetworkRequests(snapshot).reasons, []);
    assert.equal(replay.outcome, "reconciled", replay.reasons.join("; "));
    const openingDispatch = replay.requests.find(({ dispatch }) => dispatch.type === "Document" && dispatch.loader === before.loader).dispatch;
    assert.equal(openingDispatch.homeUrlSha256, receipt.urlSha256);
    assert.equal(peer.status, "verified", peer.blocked.join("; "));
    // A same-realm away-and-back after the last parser read can leave the
    // sampled URL and all cleanup checkpoints looking like Home.
    for (const frame of [receipt.frame, "unrelated-frame", undefined]) {
      const altered = structuredClone(evidence);
      for (const journal of [altered.platformLifecycle, altered.harnessClosedLifecycle]) {
        const readAt = journal.documents.at(-1).identityObservation.finishedAt;
        const third = (journal.boundaries.endedAt - readAt) / 3;
        assert.ok(third > 0);
        journal.events.push(
          { ...receipt, frame, path: "/elsewhere", urlSha256: createHash("sha256").update(origin + "/elsewhere").digest("hex"), receivedAt: readAt + third },
          { ...receipt, frame, receivedAt: readAt + 2 * third });
        journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
      }
      const network = reconcileNativeNetwork(altered);
      assert.equal(network.outcome, "unknown", `late history with frame ${frame ?? "missing"}`);
      assert.deepEqual(network.reasons, ["Leptos Home has no bound same-document history observation"]);
    }
    assert.ok(replayPeerApplicability(snapshot, workers, { ...replay }).blocked.includes("native-parser-document-network-unmatched"));
    const stripped = structuredClone(snapshot);
    stripped.documents.pop();
    stripped.events = stripped.events.filter((e) => e.event !== "Page.navigatedWithinDocument");
    const missingHome = reconcileNativeNetwork({ ...evidence, platformLifecycle: stripped });
    assert.equal(missingHome.outcome, "unknown");
    assert.deepEqual(missingHome.reasons, ["Same-document Home parser observation does not match the Leptos cleanup"]);
    for (const navigation of [{ ...evidence.nativeCleanup.navigation, via: "other" },
      { ...evidence.nativeCleanup.navigation, path: "/elsewhere" }]) {
      const relabelled = reconcileNativeNetwork({ ...evidence, platformLifecycle: stripped,
        nativeCleanup: { ...evidence.nativeCleanup, navigation } });
      assert.equal(relabelled.outcome, "unknown");
      assert.deepEqual(relabelled.reasons, missingHome.reasons);
    }
    const scopeReplays = [undefined, null, old.scope].map((scope) => {
      const after = { ...home, scope };
      if (scope === undefined) delete after.scope;
      const { outcome, reasons } = reconcileNativeNetwork({ ...evidence, platformLifecycle: stripped,
        nativeCleanup: { ...evidence.nativeCleanup, after } });
      return { outcome, reasons };
    });
    assert.deepEqual(scopeReplays, Array.from({ length: 3 }, () => ({ outcome: "unknown", reasons: missingHome.reasons })),
      "Missing, null, and copied landing scopes must not waive the Home receipt");
    const forgedScope = structuredClone(evidence);
    forgedScope.nativeCleanup.after.scope = "forged-home-scope";
    for (const j of [forgedScope.platformLifecycle, forgedScope.harnessClosedLifecycle]) j.documents.at(-1).scope = "forged-home-scope";
    const withInventory = structuredClone(forgedScope);
    withInventory.nativeCleanup.after.scopes.find((s) => s.scope === home.scope).scope = "forged-home-scope";
    const withRelease = structuredClone(forgedScope);
    withRelease.nativeCleanup.released.scope = "forged-home-scope";
    const disconnected = structuredClone(evidence);
    disconnected.nativeCleanup.after.scopes.find((s) => s.scope === home.scope).connected = false;
    const wrongBeforePath = structuredClone(evidence);
    wrongBeforePath.nativeCleanup.before.document.path = "/marketplace/en-US/item_2";
    const realmMutations = [undefined, "forged-home-realm"].map((realm) => {
      const after = { ...home, realm };
      if (realm === undefined) delete after.realm;
      return { ...evidence, platformLifecycle: stripped, harnessClosedLifecycle: structuredClone(stripped),
        nativeCleanup: { ...evidence.nativeCleanup, after } };
    });
    const mutateJournals = (alter) => {
      const copy = structuredClone(evidence);
      for (const j of [copy.platformLifecycle, copy.harnessClosedLifecycle]) alter(j);
      return copy;
    };
    const extraOpening = mutateJournals((j) => {
      j.documents.splice(-1, 0, { ...j.documents[0], observer: "forged-opening-observer", scope: "forged-opening-scope" });
    });
    const wrongOpeningObserver = mutateJournals((j) => { j.documents[0].observer = "forged-opening-observer"; });
    const wrongOpeningScope = mutateJournals((j) => { j.documents[0].scope = "forged-opening-scope"; });
    const opening = snapshot.documents[0], binding = snapshot.realms.find((r) => r.realm === old.realm);
    assert.ok(old.at < opening.observedAt);
    const missingCreation = mutateJournals((j) => {
      const i = j.events.findIndex((e) => e.event === "Runtime.executionContextCreated" && e.uniqueId === binding.uniqueId);
      assert.notEqual(i, -1);
      j.events.splice(i, 1);
    });
    const earlyDestruction = mutateJournals((j) => {
      j.events.push({ event: "Runtime.executionContextDestroyed", receivedAt: (old.at + opening.observedAt) / 2,
        context: binding.context, uniqueId: binding.uniqueId });
      j.events.sort((a, b) => a.receivedAt - b.receivedAt);
    });
    const wrongHome = createHash("sha256").update(`http://127.0.0.1:${server.address().port === 1 ? 2 : 1}/`).digest("hex");
    const otherPort = mutateJournals((j) => {
      j.events.find((e) => e.event === "Page.navigatedWithinDocument").urlSha256 = wrongHome;
      j.documents.at(-1).identityObservation.documentSha256 = wrongHome;
    });
    const missingOrigin = mutateJournals((j) => {
      delete j.events.find((e) => e.event === "Network.requestWillBeSent" && e.request === openingDispatch.request).homeUrlSha256;
    });
    const wrongLandingFrame = mutateJournals((j) => {
      j.events.find((e) => e.event === "Page.navigatedWithinDocument").frame = "unrelated-frame";
    });
    const cases = { forgedScope, withInventory, withRelease, disconnected, wrongBeforePath, missingRealm: realmMutations[0], renamedRealm: realmMutations[1],
      extraOpening, wrongOpeningObserver, wrongOpeningScope, missingCreation, earlyDestruction, otherPort, missingOrigin, wrongLandingFrame };
    assert.deepEqual(Object.fromEntries(Object.entries(cases).map(([key, e]) => [key, reconcileNativeNetwork(e).outcome])),
      Object.fromEntries(Object.keys(cases).map((key) => [key, "unknown"])));
    assert.equal(reconcileNativeNetwork({ ...evidence, architecture: "next-pages" }).outcome, "unknown");
    assert.equal(reconcileNativeNetwork({ ...evidence, nativeCleanup: { ...evidence.nativeCleanup,
      after: { ...home, scope: old.scope } } }).outcome, "unknown");
    assert.equal(reconcileNativeNetwork({ ...evidence, nativeCleanup: { ...evidence.nativeCleanup,
      navigation: { ...evidence.nativeCleanup.navigation, at: clickedAt + 1 } } }).outcome, "unknown");
    for (const alter of [
      (j, i) => { j.events.splice(i, 1); },
      (j, i) => { j.events[i].loader = "wrong-loader"; },
      (j, i) => { j.events[i].urlSha256 = "0".repeat(64); },
      (j, i) => { j.events[i].receivedAt = home.at + 1; },
      (j, i) => { j.events[i].receivedAt = clickedAt - 1; },
      (j, i) => { j.events.push({ ...j.events[i] }); },
      (j, i) => { j.events.push({ ...j.events[i], path: null, urlSha256: null, navigationType: "fragment" }); },
      (j, i) => { j.events.push({ event: "Runtime.executionContextsCleared", receivedAt: j.events[i].receivedAt }); },
      (j) => { j.documents.shift(); },
      (j) => { delete j.contextConfiguration.leptosHome; },
    ]) {
      const saved = structuredClone(snapshot);
      alter(saved, saved.events.findIndex((e) => e.event === "Page.navigatedWithinDocument"));
      assert.ok(nativeNetworkRequests(saved).reasons.includes("Leptos Home has no bound same-document history observation"));
    }
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("Leptos Home document replacement still reconciles without a history receipt", { timeout: 15000 }, async () => {
  const server = createServer((req, res) => {
    res.setHeader("content-type", "text/html");
    res.end(req.url === "/" ? "<!doctype html><main>Home</main>"
      : '<!doctype html><header><a href="/">Home</a></header><article class="marketplace">Item</article>');
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const context = await browser.newContext({ serviceWorkers: "block" });
    await context.addInitScript(installResourceObserver);
    const page = await context.newPage(), cdp = await context.newCDPSession(page);
    const journal = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: true, leptosHome: true });
    const network = observeNetwork(page);
    await journal.enable(); network.attachCDP(cdp, journal);
    await journal.enableDomains(); await journal.startObservation(); journal.markApplicationStart();
    const audit = new ResourceAudit(page, cdp, true, journal);
    const recordDocument = async (sample) => journal.recordDocument({ observer: sample.observer, scope: sample.scope,
      url: sample.document, native: await page.evaluate(nativeDOM) }, sample);
    await page.goto(`http://127.0.0.1:${server.address().port}/marketplace/en-US/item_1`);
    const old = await audit.checkpoint(); await recordDocument(old);
    const cleanup = await audit.cleanup({ timeoutMs: 5000, observationMs: 25, network, runtimeErrors: [] });
    assert.notEqual(cleanup.after?.realm, old.realm);
    await recordDocument(await audit.checkpoint());
    await network.drain(); const snapshot = await journal.finishObservation({ observationMs: 25 });
    assert.ok(snapshot.documents.every((doc) => doc.historyHome === undefined));
    const evidence = { architecture: "leptos", environment: { js: true }, platformLifecycle: snapshot,
      steps: [{ resources: old }], requestLedger: network.rows, nativeCleanup: cleanup };
    const replay = reconcileNativeNetwork(evidence);
    assert.equal(replay.outcome, "reconciled", replay.reasons.join("; "));
    const home = replay.requests.filter(({ dispatch }) => dispatch.type === "Document" && dispatch.path === "/");
    assert.equal(home.length, 1);
    assert.notEqual(home[0].dispatch.loader, snapshot.documents[0].loader);
    assert.equal(home[0].terminal.event, "Network.loadingFinished");
    const withoutHomeDigests = structuredClone(snapshot);
    for (const e of withoutHomeDigests.events) delete e.homeUrlSha256;
    assert.equal(reconcileNativeNetwork({ ...evidence, platformLifecycle: withoutHomeDigests }).outcome, "reconciled");
    const lateClick = { ...cleanup, navigation: { ...cleanup.navigation, at: cleanup.after.at } };
    assert.equal(reconcileNativeNetwork({ ...evidence, nativeCleanup: lateClick }).outcome, "unknown");
  } finally {
    await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("only the specific unique-context protocol rejection is terminal evidence", async () => {
  for (const [message, expected] of [["cdpSession.send: Protocol error (Runtime.evaluate): uniqueContextId not found", "context-not-found"],
    ["cdpSession.send: Protocol error (Runtime.evaluate): Cannot find context with specified id", "context-not-found"],
    ["Session closed", "probe-failed"], ["Target closed", "probe-failed"], ["uniqueContextId not found", "probe-failed"], ["Execution context was destroyed", "probe-failed"]]) {
    const cdp = new EventEmitter(); cdp.send = async () => { throw new Error(message); };
    const journal = new PlatformLifecycle(cdp); journal.realms.set("old", { uniqueId: "observed-native-unique-id" });
    assert.equal((await journal.probeRealm("old")).outcome, expected);
  }
  const cdp = new EventEmitter(); cdp.send = async () => new Promise(() => {});
  const journal = new PlatformLifecycle(cdp); journal.realms.set("old", { uniqueId: "observed-native-unique-id" });
  assert.equal((await journal.probeRealm("old", 5)).outcome, "probe-timeout");
});

test("real document replacement can hide a cached old realm from CDP", { timeout: 60000 }, async (t) => {
  const server = createServer((req, res) => {
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><link rel="icon" href="data:,"><header><a href="/after">Away</a></header>
      <article class="marketplace"><h1>Native document</h1></article>
      <script>window.addEventListener("pageshow", (event) => { window.restored = event.persisted; });</script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  const base = `http://127.0.0.1:${server.address().port}`;
  t.after(async () => { server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); });
  for (const cache of [false, true]) await t.test(cache ? "cached" : "destroyed", async (t) => {
    // Use the same full executable with one control that actually restores the old realm.
    const browser = cache ? await chromium.launch({ headless: true, executablePath: chromium.executablePath(),
      ignoreDefaultArgs: ["--disable-back-forward-cache"], args: ["--enable-automation", "--enable-features=BackForwardCache"] })
      : (await launchNativeChromium(chromium)).browser;
    t.after(() => browser.close());
    const context = await browser.newContext({ serviceWorkers: "block" });
    await context.addInitScript(installResourceObserver);
    const page = await context.newPage();
    // Let Chromium initialize its browser UI before starting the target journal.
    await page.goto(base + "/warmup");
    const cdp = await context.newCDPSession(page);
    const journal = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: true });
    try {
      await journal.enable(); await journal.enableDomains(); await journal.startObservation(); journal.markApplicationStart();
      const audit = new ResourceAudit(page, cdp, true, journal);
      const observe = async (path) => {
        const sample = await audit.checkpoint();
        await journal.recordDocument({ observer: randomUUID(), scope: sample.scope, url: { path }, native: await page.evaluate(nativeDOM) }, sample);
        return sample;
      };
      await page.goto(base + "/before");
      const before = await observe("/before"), retiredAt = performance.now();
      await page.getByRole("link", { name: "Away" }).click();
      const after = await observe("/after"), retired = audit.retired(before, after);
      assert.notEqual(after.realm, before.realm);
      assert.equal(retired.owned, null);
      assert.equal(retired.probeAvailable, false);
      const options = { realm: before.realm, retiredAt, observationMs: 25 };
      const sealed = await journal.finishObservation({ observationMs: options.observationMs, realms: [before.realm] });
      await page.goBack({ waitUntil: "commit", timeout: 5000 });
      await page.waitForFunction((persisted) => window.restored === persisted, cache, { timeout: 5000 });
      assert.equal(await page.evaluate(() => window.restored), cache, "Check actual BFCache restoration independently of the CDP observer");
      assert.equal((await audit.checkpoint()).realm === before.realm, cache);
      const proof = validatePlatformRetirement(sealed, options);
      assert.equal(proof.destruction?.event, "Runtime.executionContextsCleared");
      assert.equal(proof.terminalProbe?.outcome, "context-not-found");
      const policy = sealed.events.find((row) => row.event === "browser-bfcache-policy");
      assert.equal(policy?.disabled, !cache);
      if (cache) {
        assert.equal(proof.outcome, "unknown");
        assert.match(proof.reasons.join("; "), /disabled back-forward cache absent/);
      } else {
        assert.equal(proof.outcome, "proved", proof.reasons.join("; "));
      }
      for (const [name, mutate] of [
        ["missing", (events, i) => events.splice(i, 1)],
        ["from another target", (events, i) => { events[i].target = "another-page"; }],
        ["from another context", (events, i) => { events[i].context = "another-context"; }],
        ["too late", (events, i) => { events.push(events.splice(i, 1)[0]); }],
        ["timed out", (events, i) => { events[i].startedAt = events[i].receivedAt - 1001; }],
        ["duplicate", (events, i) => events.splice(i, 0, { ...events[i] })],
      ]) {
        const changed = structuredClone(sealed);
        mutate(changed.events, changed.events.findIndex((row) => row.event === "browser-bfcache-policy"));
        const replayed = validatePlatformRetirement(changed, options);
        assert.equal(replayed.outcome, "unknown", name);
        assert.match(replayed.reasons.join("; "), /disabled back-forward cache absent/, name);
      }
    } finally {
      await journal.close();
      await context.close();
    }
  });
});

test("CDP correlates real realms/frames/worker targets and WebSocket closure without claiming cleanup", { timeout: 30000 }, async () => {
  const server = createServer((req, res) => {
    if (req.url === "/worker.js") { res.setHeader("content-type", "text/javascript"); res.end('postMessage("ready");setInterval(()=>{},1000)'); }
    else { res.setHeader("content-type", "text/html"); res.end('<!doctype html><article class="marketplace"><h1>Native document</h1></article>'); }
  });
  server.on("upgrade", (req, socket) => {
    const accept = createHash("sha1").update(req.headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64");
    socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
    socket.once("data", () => socket.end(Buffer.from([0x88, 0x02, 0x03, 0xe8]))); socket.on("error", () => {});
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser, journal;
  try {
    browser = await chromium.launch({ headless: true }); const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    try {
      const page = await context.newPage(), cdp = await context.newCDPSession(page);
      journal = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession()); await journal.enable();
      await journal.enableDomains();
      await journal.startObservation(); journal.markApplicationStart();
      const audit = new ResourceAudit(page, cdp, true, journal), base = `http://127.0.0.1:${server.address().port}`;
      await page.goto(base + "/before?token=SECRET"); const before = await audit.checkpoint();
      assert.equal((await journal.probeRealm(before.realm)).outcome, "still-executable");
      await page.evaluate(() => new Promise((resolve) => { globalThis.worker = new Worker("/worker.js"); worker.onmessage = () => resolve(); }));
      await page.evaluate(() => new Promise((resolve, reject) => {
        const socket = new WebSocket(location.origin.replace("http:", "ws:") + "/socket?token=SECRET");
        socket.onopen = () => socket.close(); socket.onclose = () => resolve(); socket.onerror = reject;
      }));
      const retiredAt = performance.now(); await page.goto(base + "/after"); const after = await audit.checkpoint();
      const terminal = await journal.probeRealm(before.realm); assert.equal(terminal.outcome, "context-not-found", JSON.stringify(terminal));
      assert.equal((await journal.probeRealm("unobserved-realm")).outcome, "unavailable");
      await journal.finishObservation({ observationMs: 25, realms: [before.realm] });
      const snapshot = journal.snapshot(), old = snapshot.realms.find((r) => r.realm === before.realm), next = snapshot.realms.find((r) => r.realm === after.realm);
      const discovery = snapshot.events.filter((e) => e.event === "Target.setDiscoverTargets");
      assert.equal(discovery.length, 1); assert.deepEqual(discovery[0].params, { discover: true }); assert.deepEqual(discovery[0].result, {});
      assert.ok(discovery[0].startedAt <= discovery[0].receivedAt && discovery[0].receivedAt <= snapshot.events.find((e) => e.event === "Target.getTargets" && e.phase === "initial").startedAt);
      assert.ok(old && next); assert.notEqual(old.uniqueId, next.uniqueId); assert.equal(old.frame, next.frame); assert.notEqual(old.loader, next.loader);
      assert.ok(snapshot.events.some((e) => e.event === "Runtime.executionContextDestroyed" && e.context === old.context
        || e.event === "Runtime.executionContextsCleared" && e.contexts.some((c) => c.uniqueId === old.uniqueId)));
      const created = snapshot.events.find((e) => e.event === "Network.webSocketCreated");
      assert.ok(created); assert.ok(snapshot.events.some((e) => e.event === "Network.webSocketHandshakeResponseReceived" && e.request === created.request && e.status === 101));
      assert.ok(snapshot.events.some((e) => e.event === "Network.webSocketClosed" && e.request === created.request));
      assert.ok(snapshot.events.some((e) => e.event === "Target.targetCreated" && e.type === "worker"));
      const proof = validatePlatformRetirement(snapshot, { realm: before.realm, retiredAt, observationMs: 25 });
      assert.equal(proof.outcome, "unknown"); assert.ok(proof.reasons.some((r) => r.includes("worker")));
      assert.ok(proof.sockets.some((s) => s.closed), "Native closed socket remains in terminal ledger even when worker coverage blocks proof");
      const unclosed = structuredClone(snapshot); unclosed.events = unclosed.events.filter((e) => e.event !== "Network.webSocketClosed");
      assert.ok(validatePlatformRetirement(unclosed, { realm: before.realm, retiredAt, observationMs: 25 }).reasons.some((r) => r.includes("no native close receipt")));
      assert.equal(snapshot.coverage.sharedWorkerOwnership, false); assert.equal(snapshot.coverage.serverSocketPeerClosure, false);
      assert.ok(!JSON.stringify(snapshot).includes("SECRET"));
      const retired = audit.retired(before, after); assert.equal(retired.owned, null); assert.equal(retired.probeAvailable, false);
      const frozen = snapshot.events.length; await page.reload(); assert.equal(snapshot.events.length, frozen);
    } finally { await context.close(); }
  } finally {
    if (journal) await journal.close(); if (browser) await browser.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});
