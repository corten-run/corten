import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import { randomUUID } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { settings, alertsFromReadback, evidenceEpochMs, nativeFailures, sha256 } from "./contract.mjs";
import { architecture, classifyDisabledPreloads, LeptosSubmitTeardownError, LivewireSubmitTeardownError, nativeDOM, nativeForm, NuxtSubmitTeardownError, observeLeptosSubmit, observeLivewireSubmit, observeNuxtSubmit, observeNetwork, responseDocument,
  sanitizeNative, visibleDOM, observedContext, closeObservedContext } from "./observe.mjs";
import { UpstreamAudit, reconcileUpstream, upstreamReadFailures } from "./upstream.mjs";
import { capturedLandingIconSettlement, reconcileRequests } from "./ledger.mjs";
import { accountsForActionResources, astroEnhancedAction, cleanupObserved, cortenHoverReleaseAt, replayDocumentNavigation, replayJSReplacement,
  replayHotwireDocumentResources, replayLeptosDocumentResources, replayLivewireDocumentResources, replaySvelteKitDocumentResources, replaySvelteKitDocumentSample,
  svelteKitTimerReleaseAt, svelteKitTimerReleased, unattributedCleanup,
  usesMarkedReplacementHome, usesReplacementDocumentResources } from "./document-navigation.mjs";
import { comparePage } from "../marketplace/check.mjs";
import { labels } from "../marketplace/records.mjs";
import { leptosWriteEndpoint, leptosWriteMissing, navigationDestination, nuxtSubmitMissing, nuxtWriteEndpoint, replacementHome, writeDestination } from "./navigation.mjs";
import { mutationProbes } from "./probes.mjs";
import { hotwireResourceObserverSource, installResourceObserver, leptosResourceObserverSource, livewireResourceObserverSource,
  nuxtResourceObserverSource, ResourceAudit } from "./resources.mjs";
import { PlatformLifecycle, validatePlatformRetirement, classifyNoJSRequests, hotwireProgressPending, hotwireRenderFramePending, nativeNetworkEvent } from "./lifecycle.mjs";
import { BindingLinkObserver } from "./binding-links.mjs";
import { beginBindingWindow, bindingFormSelector, finishBindingWindow, nuxtActionWriteEndpoint, nuxtBindingReceiptSha256, replayActionBinding } from "./binding-window.mjs";
import { inspectScopedBinding } from "./scopes.mjs";
import { retainPublicJSON } from "./native-responses.mjs";
import { lacksLivewireRetirement, lacksLivewireWrite, missingLivewireRetirement, missingLivewireWrite } from "./capture.mjs";

function lateHomeBinding(evidence, events) {
  const { nativeCleanup: c, platformLifecycle: observed, requestLedger: requests, requestLedgerEndedAt: ledgerEnd } = evidence;
  if (c?.outcome !== "unsupported" || c.retired?.owned !== null || c.navigation?.via !== "native-header-link"
    || c.navigation.path !== "/" || !c.landingResources?.realm || !c.landingResources.scope || !c.before?.realm
    || c.before.realm === c.landingResources.realm || c.after?.realm !== c.landingResources.realm
    || !c.terminalResources || c.landingResources.document?.path !== "/" || c.terminalResources.document?.path !== "/"
    || c.terminalResources.realm !== c.landingResources.realm || c.terminalResources.scope !== c.landingResources.scope
    || !Number.isFinite(c.landingSettledAt) || !(c.landingSettledAt < observed?.boundaries.endedAt)
    || !observed.target?.context || !requests.every((r) => r.completed && !r.failure && !r.captureError)
    || !events.slice(observed.events.length).some(nativeNetworkEvent)) return;
  const { realm, scope, observer } = c.landingResources;
  const docs = observed.documents.filter((d) => d.realm === realm && d.scope === scope && d.observer === observer && d.path === "/");
  if (docs.length !== 1) return;
  const [home] = docs, binding = observed.realms.find((r) => r.realm === realm);
  if (!binding?.uniqueId || home.identityObservation?.uniqueId !== binding.uniqueId || !home.identityObservation.documentSha256
    || home.frame !== binding.frame || home.loader !== binding.loader) return;
  const late = events.filter((r) => r.event === "Network.requestWillBeSent" && r.receivedAt > c.landingSettledAt);
  if (!late.length || !late.every((r) => r.receivedAt <= ledgerEnd && r.method === "GET" && r.type === "Fetch"
    && r.frame === binding.frame && r.loader === binding.loader && r.document?.urlSha256 === home.identityObservation.documentSha256
    && r.sameDocumentOrigin === true && r.redirectStatus === null)) return;
  return binding;
}

// A semantic DOM observation, not an application-provided "hydrated" mark.
export function semanticSignature() {
  return JSON.stringify([document.querySelector("article.marketplace h1")?.textContent,
    [...document.querySelectorAll("[data-listing-id]")].map((v) => v.getAttribute("data-listing-id")),
    [...document.querySelectorAll("[data-offer-id]")].map((v) => v.getAttribute("data-offer-id")),
    document.querySelector(".marketplace__message")?.textContent,
    document.querySelector("article.marketplace") === null ? document.body?.textContent : null]);
}
export async function waitForSemanticChange(page, before, transitions = [], deadline = performance.now() + settings.actionTimeoutMs) {
  // Playwright waitForFunction calls window.eval, which a native CSP may forbid.
  // Poll the observer from the host instead; never relax CSP or redispatch an action.
  while (performance.now() < deadline) {
    try {
      if (await page.evaluate(semanticSignature) !== before) return;
    } catch (e) {
      // Native document navigation can replace the context while it is sampled.
      // Keep that event, as waitForFunction did, and sample the replacement document.
      if (!e.message.includes("Execution context was destroyed")) throw e;
      transitions.push({ kind: "execution-context-replaced", error: e.message });
    }
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error(`Native semantic DOM change not observed within ${settings.actionTimeoutMs} ms`);
}

async function readAstroRoute(page, deadline, error) {
  if (performance.now() >= deadline) throw error;
  let timer;
  try {
    const sample = await Promise.race([
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(error), Math.ceil(deadline - performance.now()));
      }),
      page.evaluate(() => globalThis.__fullstackBrowserAudit?.astroRoute()),
    ]);
    if (performance.now() >= deadline) throw error;
    if (!sample?.realm) throw new Error("Document-start resource instrumentation absent");
    return sample;
  } finally { clearTimeout(timer); }
}

export function readAstroAnnouncement(page, deadline) {
  return readAstroRoute(page, deadline, new Error("Astro route announcement not observed before the action deadline"));
}

export async function waitForAstroRoute(page, prior, deadline) {
  const timeout = new Error("Astro route announcement and transition did not settle within the action deadline");
  while (performance.now() < deadline) {
    try {
      const sample = await readAstroRoute(page, deadline, timeout);
      // A replacement uses the existing strict document-retirement checks.
      if (sample.realm !== prior.realm || sample.settled && sample.announcement !== prior.announcement) return;
    } catch (error) {
      if (!/Execution context was destroyed|Cannot find context with specified id/.test(error.message)) throw error;
      // Context loss alone proves nothing. Read the new realm within the same deadline.
    }
    const remaining = deadline - performance.now();
    if (remaining > 0) await new Promise((resolve) => setTimeout(resolve, Math.min(25, remaining)));
  }
  throw timeout;
}

export async function waitForInitialReactHydration(page, deadline) {
  // Synchronize the initial read, not the readiness verdict. React can still
  // mutate input attributes after the load and network-idle events.
  const timeout = new Error("React initial hydration did not finish within the action deadline");
  while (performance.now() < deadline) {
    let timer;
    try {
      const ready = await Promise.race([
        page.evaluate(() => Number.isFinite(globalThis.__hydratedAt)
          && globalThis.__hydratedAt >= 0 && globalThis.__hydratedAt <= performance.now()),
        new Promise((_, reject) => { timer = setTimeout(() => reject(timeout), Math.max(0, deadline - performance.now())); }),
      ]);
      if (performance.now() >= deadline) throw timeout;
      if (ready) return;
    } finally { clearTimeout(timer); }
    await new Promise((resolve) => setTimeout(resolve, Math.max(0, Math.min(25, deadline - performance.now()))));
  }
  throw timeout;
}
function message(step, locale, record) {
  if (step.kind === "invalid-email") return labels[locale].invalid_email;
  if (step.kind === "invalid-price") return labels[locale].invalid_price;
  if (step.kind !== "accepted-write") return "";
  const values = { email: step.input.email, title: record.title,
    price: new Intl.NumberFormat(locale, { style: "currency", currency: "USD" }).format(1.25) };
  return labels[locale].alert_set.replace(/\{(email|title|price)\}/g, (_, key) => values[key]);
}
export async function readStore(base, specification, request, observation = null, phase = null, withClock = false) {
  if (!specification) return { outcome: "unsupported", reason: "No independent native alert-store readback configured", alerts: null };
  assert.ok(request?.get, "readback requires the browser context's API cookie jar");
  const observed = { observer: randomUUID(), outcome: "failed", via: "independent-read", path: specification.path, status: null, alerts: null };
  if (observation) Object.assign(observed, { requestId: randomUUID(), context: observation.byRequest.get(request)?.id ?? null,
    app: observation.app, case: observation.case, round: observation.round, source: observation.source, phase, startedAt: evidenceEpochMs(), finishedAt: null, responseEvidence: null });
  else if (withClock) Object.assign(observed, { startedAt: evidenceEpochMs(), finishedAt: null });
  if (withClock) observed.clock = { startedAt: performance.now(), finishedAt: null };
  try {
    const response = await request.get(base + specification.path, { maxRedirects: 0, headers: { accept: "application/json", "cache-control": "no-cache" }, timeout: 5000 });
    observed.status = response.status();
    assert.equal(observed.status, 200, "independent native store readback failed");
    assert.match(response.headers()["content-type"] ?? "", /^application\/json\b/);
    const body = observation ? await response.body() : null;
    observed.alerts = alertsFromReadback(observation ? JSON.parse(body.toString("utf8")) : await response.json());
    if (observation) {
      observed.responseSha256 = sha256(body);
      try { observed.responseEvidence = retainPublicJSON(observation.store, body, "state",
        { requestId: observed.requestId, responseSha256: observed.responseSha256, path: observed.path, status: observed.status }); }
      catch { observed.captureFailure = "public-readback-unproved"; }
    }
    if (observation || withClock) observed.finishedAt = evidenceEpochMs();
    if (withClock) observed.clock.finishedAt = performance.now();
    return { ...observed, outcome: "read" };
  } catch (e) { e.readback = { ...observed, reason: e.message }; throw e; }
}
export async function dispatch(page, step, deadline, pinnedForm = null) {
  const options = () => {
    if (deadline === undefined) return undefined;
    const timeout = deadline - performance.now();
    if (timeout <= 0) throw new Error("Native action not dispatched before the action deadline");
    return { timeout };
  };
  if (["initial", "reset", "missing", "return"].includes(step.kind)) return page.goto(new URL(step.path, page.url()).href, { waitUntil: "load" });
  if (step.kind === "navigate") return page.locator(`.marketplace__contents a[href="${step.path}"]`).first().click(options());
  if (step.kind === "show-all") return page.locator(".marketplace__more").click(options());
  if (["filter", "sort"].includes(step.kind)) {
    const form = page.locator(".marketplace__listings form");
    await form.locator('[name="seller"]').fill(step.query.seller, options());
    await form.locator('[name="sort"]').selectOption(step.query.sort ?? "asc", options());
    return form.locator('[type="submit"]').click(options());
  }
  if (pinnedForm) {
    const controls = [];
    try {
      for (const selector of ['[name="email"]', '[name="target_price"]', '[type="submit"]']) {
        const control = await pinnedForm.$(selector);
        assert.ok(control, nuxtSubmitMissing);
        controls.push(control);
      }
      await controls[0].fill(step.input.email, options());
      await controls[1].fill(step.input.target_price, options());
      if (step.kind === "invalid-email") await pinnedForm.evaluate((f) => { f.noValidate = true; });
      return await controls[2].click(options());
    } finally { await Promise.all(controls.map((control) => control.dispose().catch(() => {}))); }
  }
  const form = page.locator(bindingFormSelector);
  await form.locator('[name="email"]').fill(step.input.email, options());
  await form.locator('[name="target_price"]').fill(step.input.target_price, options());
  // Only bypass HTML validation for the server-invalid test. Native submit,
  // CSRF/session controls and framework enhancement are otherwise untouched.
  if (step.kind === "invalid-email") await form.evaluate((f) => { f.noValidate = true; }, undefined, options());
  return form.locator('[type="submit"]').click(options());
}

export async function runJourney({ browser, app, base, profile, records, readback, counters, bindingArtifact = null, observation = null }) {
  const environment = structuredClone(settings.profiles[profile.device]);
  const result = { case: profile.key, outcome: "failed", qualificationPassed: false, evidence: {
    environment: { ...environment, js: profile.js }, architecture: null, steps: [], failures: [], gaps: [], cleanup: null,
    readiness: { definition: "Native controls visible and enabled after load; no synthetic hydration mark. Actions themselves test usability.", actionableObservedMs: null },
    timingScope: "Host-observed elapsed time including Playwright dispatch/polling. Visible-change is an upper bound, not a hydration or comparative speed claim.",
  } };
  const evidence = result.evidence;
  evidence.bindingInstance = randomUUID();
  const context = await observedContext(browser, { javaScriptEnabled: profile.js, viewport: environment.viewport, serviceWorkers: "block", reducedMotion: "reduce" }, observation, "application");
  if (observation) evidence.context = observation.byContext.get(context).id;
  const traceCortenLanding = app === "corten" && profile.js;
  const traceAstro = app === "astro" && profile.js;
  const traceLeptos = app === "leptos" && profile.js;
  const traceSvelteKit = app === "sveltekit" && profile.js;
  const traceHotwire = app === "rails" && profile.js;
  const traceLivewire = app === "laravel" && profile.js;
  const traceNuxt = app === "nuxt" && profile.js;
  if (!traceCortenLanding && !traceAstro && !traceLeptos && !traceSvelteKit && !traceHotwire && !traceNuxt && !traceLivewire)
    await context.addInitScript(installResourceObserver);
  context.setDefaultTimeout(settings.actionTimeoutMs); context.setDefaultNavigationTimeout(settings.actionTimeoutMs);
  let network, lifecycle, resources, bindings, documentResources;
  const runtimeErrors = [];
  const started = performance.now();
  const leptosWrites = app === "leptos" && profile.js;
  evidence.clock = { origin: "node.performance.now", startedAt: started, ...(observation || leptosWrites || traceNuxt || traceLivewire ? { timeOrigin: performance.timeOrigin } : {}) };
  const upstream = new UpstreamAudit(counters);
  evidence.upstreamLedger = upstream.ledger;
  const closeCaseContext = async () => {
    const beforeClose = performance.now();
    if (bindings) try { await bindings.close(); } catch (error) { evidence.failures.push(`Binding observer detach: ${error.message}`); }
    try {
      const { closeStartedAt, closeCompletedAt } = await closeObservedContext(browser, context, observation);
      evidence.cleanup = { contextClosed: !browser.contexts().includes(context), closeMs: closeCompletedAt - beforeClose,
        closeStartedAt, closeCompletedAt,
        nativePageScope: evidence.nativeCleanup ?? null };
    } catch (e) { evidence.cleanup = { contextClosed: false, error: e.message, nativePageScope: null }; evidence.failures.push("Browser context cleanup failed"); }
  };
  try {
    await upstream.start();
    await context.route("**/*", (route) => new URL(route.request().url()).origin === base ? route.continue() : route.abort("blockedbyclient"));
    const page = await context.newPage();
    page.on("pageerror", (e) => runtimeErrors.push(e.message));
    network = observeNetwork(page);
    const cdp = await context.newCDPSession(page);
    if (app === "nextjs" && profile.js) {
      bindings = new BindingLinkObserver(cdp, bindingArtifact); await bindings.enable();
      evidence.bindingArtifact = bindingArtifact ? { sha256: bindingArtifact.sha256, imageId: bindingArtifact.imageId, sourceCommit: bindingArtifact.sourceCommit } : null;
    }
    lifecycle = new PlatformLifecycle(cdp, await browser.newBrowserCDPSession(), { javaScriptEnabled: profile.js,
      ...(traceLeptos ? { leptosHome: true } : {}), ...(leptosWrites ? { leptosWrites } : {}),
      ...(traceSvelteKit ? { svelteKitData: true } : {}), ...(traceHotwire ? { hotwireHome: true } : {}),
      ...(traceLivewire ? { livewireHome: true } : {}),
      ...(traceAstro ? { astroHistory: true } : {}),
      ...(app === "nuxt" ? { nuxtDocumentResources: true } : {}),
      ...(app === "nextjs" && profile.js ? { nextDocumentResources: true } : {}),
      ...(usesMarkedReplacementHome(app) ? { replacementHome: true } : {}) }); await lifecycle.enable();
    network.attachCDP(cdp, lifecycle);
    resources = new ResourceAudit(page, cdp, profile.js, lifecycle);
    await lifecycle.enableDomains(); await cdp.send("Network.setCacheDisabled", { cacheDisabled: true });
    if (traceCortenLanding || traceAstro)
      await lifecycle.observeCortenRegistrations(`(${installResourceObserver.toString()})(true);`, traceAstro ? "astro" : undefined);
    if (traceLeptos) await lifecycle.observeLeptosRegistrations(leptosResourceObserverSource);
    if (traceSvelteKit) await lifecycle.observeCortenRegistrations(`(${installResourceObserver.toString()})("sveltekit");`, "sveltekit");
    if (traceHotwire) await lifecycle.observeCortenRegistrations(hotwireResourceObserverSource, "hotwire");
    if (traceNuxt) await lifecycle.observeCortenRegistrations(nuxtResourceObserverSource, "nuxt");
    if (traceLivewire) await lifecycle.observeCortenRegistrations(livewireResourceObserverSource, "livewire");
    if (environment.network) await cdp.send("Network.emulateNetworkConditions", environment.network);
    await cdp.send("Emulation.setCPUThrottlingRate", { rate: environment.cpu });
    await lifecycle.startObservation();
    // No native 404/error page is used as a start document: its late subresource
    // events would contaminate the next action's ledger. This is a diagnostic
    // about:blank arrival, not the historical cross-site timing profile.
    await page.goto("about:blank");
    evidence.resourceBaseline = await resources.checkpoint();
    await network.drain(); network.rows.length = 0; network.failures.length = 0; runtimeErrors.length = 0;
    lifecycle.markApplicationStart();
    const initialStore = await upstream.begin("initial-store");
    try {
      evidence.storeBefore = await readStore(base, readback, context.request, observation, "initial-store");
      if (evidence.storeBefore.outcome === "read") assert.deepEqual(evidence.storeBefore.alerts, [], "fresh case must start with an empty independent alert store");
      else evidence.gaps.push(evidence.storeBefore.reason);
    } catch (e) {
      evidence.storeBefore = e.readback ?? { outcome: "failed", alerts: null, reason: e.message };
      evidence.failures.push(`initial independent store read: ${e.message}`);
    }
    await upstream.end(initialStore);
    let previousResources = null;
    for (const step of profile.steps) {
      const row = { action: step, at: performance.now() - started, requests: [], dom: null, document: null, readback: null, upstream: null, formBefore: null, componentsBefore: [], domPassed: false,
        timing: { dispatchMs: null, visibleChangeObservedMs: null, settledObservedMs: null }, observerTransitions: [], errors: [], failures: [], lifecycleFailures: [] };
      evidence.steps.push(row);
      const upstreamPhase = await upstream.begin(step.id);
      const offset = network.rows.length, errorsAt = runtimeErrors.length, networkErrorsAt = network.failures.length;
      const before = await page.evaluate(semanticSignature);
      const nativeBefore = await page.evaluate(nativeDOM, traceLivewire && Boolean(step.input));
      if (profile.js && step.input && app === "nextjs") row.bindingWindow = await beginBindingWindow(cdp, lifecycle, resources,
        { instance: evidence.bindingInstance, case: profile.key, action: step.id });
      row.formBefore = await nativeForm(page, nativeBefore, app, profile.js, cdp, Boolean(step.input) && !traceNuxt, row.bindingWindow);
      row.componentsBefore = nativeBefore.components;
      const nuxtWrite = traceNuxt && Boolean(step.input);
      let nuxtForm;
      if (nuxtWrite) {
        let stage = "mounted handle";
        try {
          if (row.formBefore) nuxtForm = await page.$(bindingFormSelector);
          assert.ok(nuxtForm);
          row.bindingWindow = await beginBindingWindow(cdp, lifecycle, resources,
            { instance: evidence.bindingInstance, case: profile.key, action: step.id }, (observing) => { stage = observing; });
          stage = "scoped handler inspection";
          const receipt = await inspectScopedBinding(cdp, app, page.url(), row.formBefore.action, row.bindingWindow);
          row.formBefore.enhancement = receipt.binding;
          row.formBefore.bindingObservation = { trace: receipt.trace, reason: receipt.reason, window: row.bindingWindow.id };
          row.bindingWindow.nuxtReceiptSha256 = nuxtBindingReceiptSha256(row.formBefore);
          if (receipt.sites) row.bindingWindow.nuxtSites = receipt.sites;
        } catch { row.failures.push(`Nuxt pre-dispatch form observation unavailable: ${stage}`); }
      }
      if (row.bindingWindow) await finishBindingWindow(lifecycle, row.bindingWindow, row.formBefore?.enhancement);
      const leptosForm = leptosWrites && step.input ? await observeLeptosSubmit(page, row.formBefore) : null;
      if (leptosForm) {
        row.formBefore = leptosForm.form;
        try {
          await lifecycle.drainLeptosScripts();
          await lifecycle.sampleNativeClock(`leptos-${step.id}`, lifecycle, 1000, true);
        }
        catch (error) { await leptosForm.finish(); throw error; }
      }
      const finishLivewireSubmit = traceLivewire && step.input && evidence.architecture === "livewire"
        ? await observeLivewireSubmit(cdp, row.formBefore) : null;
      network.bindForm(row.formBefore);
      const at = performance.now();
      row.dispatchStartedAt = at;
      const deadline = at + settings.actionTimeoutMs;
      const observeDOM = async () => {
        if (!observation) {
          if (!leptosForm) return visibleDOM(page);
          const startedAt = evidenceEpochMs(), dom = await visibleDOM(page);
          return { ...dom, readWindow: { startedAt, finishedAt: evidenceEpochMs() } };
        }
        const sample = row.resourcesAtDOM ?? await resources.checkpoint();
        return visibleDOM(page, observation, { context: evidence.context, case: profile.key, action: step.id, scope: sample.scope,
          originatingResponse: network.originatingDocument(lifecycle.realms.get(sample.realm)) });
      };
      let astroBefore;
      try {
        let response;
        let finishNuxtSubmit;
        try {
          if (traceAstro && evidence.architecture === "astro" && astroEnhancedAction(step.kind))
            astroBefore = await readAstroAnnouncement(page, deadline);
          if (nuxtWrite) {
            assert.ok(nuxtForm && row.bindingWindow?.nuxtSites, nuxtSubmitMissing);
            finishNuxtSubmit = await observeNuxtSubmit(cdp, row.bindingWindow);
            assert.ok(finishNuxtSubmit, nuxtSubmitMissing);
          }
          response = step.kind === "initial" ? await page.goto(base + step.path, { waitUntil: "load" })
            : await dispatch(page, step, astroBefore || nuxtWrite ? deadline : undefined, nuxtForm);
          if (finishNuxtSubmit) {
            const finish = finishNuxtSubmit; finishNuxtSubmit = null;
            row.nuxtSubmit = await finish();
          }
          if (response?.status) row.navigationResponse = { status: response.status(), path: new URL(response.url()).pathname };
          row.timing.dispatchMs = performance.now() - at;
          if (step.kind !== "initial") await waitForSemanticChange(page, before, row.observerTransitions, deadline);
          row.timing.visibleChangeObservedMs = performance.now() - at;
          await page.waitForLoadState("load");
          await page.evaluate(() => globalThis.navigation?.transition?.finished);
          await page.waitForLoadState("networkidle");
          await network.settle(offset, deadline, Boolean(step.input));
          if (astroBefore) await waitForAstroRoute(page, astroBefore, deadline);
          if (profile.js && step.kind === "initial" && usesReplacementDocumentResources(app))
            await waitForInitialReactHydration(page, deadline);
          if (profile.js) await observedFrame(page, deadline);
          await network.settle(offset, deadline, Boolean(step.input));
          row.timing.settledObservedMs = performance.now() - at;
        } finally {
          if (leptosForm) row.leptosSubmit = await leptosForm.finish();
          if (finishLivewireSubmit) row.livewireSubmit = await finishLivewireSubmit();
          try { if (finishNuxtSubmit) row.nuxtSubmit = await finishNuxtSubmit(); }
          finally { await nuxtForm?.dispose().catch(() => {}); }
        }
        if (step.kind === "initial") {
          const button = page.locator('.marketplace__alert [type="submit"]');
          assert.ok(await button.isVisible() && await button.isEnabled(), "native action not usable");
          evidence.readiness.actionableObservedMs = performance.now() - at;
        }
        row.resourcesAtDOM = await resources.checkpoint();
        if (app === "nextjs" && profile.js)
          row.resourcesAtDOM = await afterNextBootstrapClock(resources, row.resourcesAtDOM, deadline);
        if (traceHotwire) {
          const settled = await afterHotwireRenderFrame(page, resources, row.resourcesAtDOM, deadline);
          if (settled !== row.resourcesAtDOM) {
            row.hotwireRenderBefore = row.resourcesAtDOM;
            row.resourcesAtDOM = settled;
          }
        }
        row.dom = await observeDOM();
        if (leptosForm) row.domObservedAt = performance.now();
        await nativeForm(page, row.dom.native, app, profile.js, cdp);
        assert.equal(row.dom.url.path, step.path, "visible logical route differs from action");
        if (step.kind === "initial") {
          assert.ok(response, "initial document response missing");
          row.document = await responseDocument(browser, response, base + step.path, observation, observation ? network.takeDocumentResponse(row.dom.originatingResponse) : null, step.id);
          evidence.architecture = architecture(app, row.dom.native);
          if (evidence.architecture.startsWith("unverified-")) evidence.architecture = architecture(app, row.document.native);
          if (evidence.architecture.startsWith("unverified-")) evidence.gaps.push("Native architecture unverified in observed DOM and independent SSR markers");
          evidence.navigationTiming = await page.evaluate(() => performance.getEntriesByType("navigation")[0]?.toJSON() ?? null);
        }
        // Offline comparisons consume captured DOM. They never supply render data.
        if (step.kind === "missing") {
          assert.equal(row.dom.page, null, "missing item rendered a marketplace record"); assert.ok(row.dom.error, "missing visible error");
        } else {
          const options = { ...step.query, message: message(step, profile.locale, records[step.itemId]) };
          comparePage(row.dom.page, records[step.itemId], profile.locale, options);
          if (row.document) comparePage(row.document.page, records[step.itemId], profile.locale, options);
        }
        row.domPassed = true;
      } catch (e) {
        // An isolated-world listener may still be installed. Do not read more
        // page evidence; stop the journey and close the context before sealing.
        if (e instanceof LeptosSubmitTeardownError || e instanceof LivewireSubmitTeardownError || e instanceof NuxtSubmitTeardownError) throw e;
        row.failures.push(e.message);
        // A timeout must retain the page that actually failed, not only the
        // planned action. Extraction may itself fail; retain that reason too.
        if (!row.dom) try { row.dom = await observeDOM(); } catch { row.failures.push("failure DOM extraction unavailable"); }
        if (!row.dom) try {
          row.failurePage = observation ? { captureFailure: "native-dom-extraction-unavailable" }
            : { native: sanitizeNative(await page.evaluate(nativeDOM)), text: (await page.locator("body").innerText()).slice(0, 4096) };
        } catch (error) { row.failurePage = { error: error.message }; }
      }
      if (observation && (row.dom?.extractionComplete !== true || row.document && row.document.extractionComplete !== true))
        evidence.gaps.push(`${step.id}: typed native DOM extraction incomplete`);
      if (step.input) {
        try {
          row.readback = await readStore(base, readback, context.request, observation, step.id, leptosWrites);
          if (row.readback.outcome === "read") assert.deepEqual(row.readback.alerts, [{ item_id: step.itemId, email: profile.steps.find((s) => s.kind === "accepted-write").input.email, target_minor: 125 }], "write/rejected-write state differs, duplicate or false success");
          else row.failures.push(row.readback.reason);
        } catch (e) { row.readback = e.readback ?? { outcome: "failed", reason: e.message, alerts: null }; row.failures.push(e.message); }
      }
      if (traceCortenLanding && row.resourcesAtDOM?.unattributedDetails?.length) {
        row.cortenRuntimeAtDOM = await lifecycle.cortenResourceReceipt(row.resourcesAtDOM);
        const releaseAt = previousResources?.realm === row.resourcesAtDOM.realm
          && cortenHoverReleaseAt(row.resourcesAtDOM, row.cortenRuntimeAtDOM);
        // Timing and the DOM observation are already saved; only the resource
        // read observes the known clock out to its full dwell, once.
        if (releaseAt && releaseAt < deadline && performance.now() < releaseAt)
          await new Promise((resolve) => setTimeout(resolve, Math.ceil(releaseAt - performance.now())));
      }
      if (traceAstro && row.resourcesAtDOM?.unattributedDetails?.length)
        row.astroRuntimeAtDOM = await lifecycle.documentResourceReceipt(row.resourcesAtDOM);
      if (traceSvelteKit && row.resourcesAtDOM?.unattributedDetails?.length)
        row.svelteKitRuntimeAtDOM = await lifecycle.svelteKitResourceReceipt(row.resourcesAtDOM);
      if (traceHotwire && row.resourcesAtDOM?.unattributedDetails?.length)
        row.hotwireRuntimeAtDOM = await lifecycle.hotwireResourceReceipt(row.resourcesAtDOM);
      if (traceNuxt && row.resourcesAtDOM?.unattributedDetails?.length)
        row.nuxtRuntimeAtDOM = await lifecycle.documentResourceReceipt(row.resourcesAtDOM);
      if (traceLivewire) {
        try { await network.settle(offset, deadline, Boolean(step.input)); }
        catch (error) { if (!row.failures.includes(error.message)) row.failures.push(error.message); }
        await network.drain();
      }
      row.resources = await resources.checkpoint();
      if (traceSvelteKit && row.resources.unattributedDetails?.length) {
        row.svelteKitRuntimeResources = await lifecycle.svelteKitResourceReceipt(row.resources);
        await settleSvelteKitNavigationTimer(row, resources, lifecycle, deadline);
      }
      lifecycle.recordDocument(row.dom, row.resources);
      if (traceCortenLanding && row.resources.unattributedDetails?.length)
        row.cortenRuntimeResources = await lifecycle.cortenResourceReceipt(row.resources);
      if (traceAstro && row.resources.unattributedDetails?.length)
        row.astroRuntimeResources = await lifecycle.documentResourceReceipt(row.resources);
      if (traceHotwire && row.resources.unattributedDetails?.length)
        row.hotwireRuntimeResources = await lifecycle.hotwireResourceReceipt(row.resources);
      if (traceNuxt && row.resources.unattributedDetails?.length)
        row.nuxtRuntimeResources = await lifecycle.documentResourceReceipt(row.resources);
      if (traceLivewire) row.livewireRuntimeResources = await lifecycle.documentResourceReceipt(row.resources);
      row.retired = resources.retired(previousResources, row.resources);
      if (previousResources && previousResources.realm !== row.resources.realm) {
        row.platformRetirement = { realm: previousResources.realm, retiredAt: at };
        row.platformRetirementProbe = await lifecycle.probeRealm(previousResources.realm);
      }
      if (row.retired?.owned === null && !row.platformRetirement) evidence.gaps.push(row.retired.reason);
      if (row.retired?.owned && Object.values(row.retired.owned).some(Boolean)) row.lifecycleFailures.push("Retired native page still owns browser resources");
      if (row.resources.unsupported.length) evidence.gaps.push(...row.resources.unsupported);
      previousResources = row.resources;
      try { if (!traceLivewire) await network.settle(offset, deadline, Boolean(step.input)); }
      catch (error) { if (!row.failures.includes(error.message)) row.failures.push(error.message); }
      await network.drain();
      network.annotate();
      row.requests = structuredClone(network.rows.slice(offset));
      classifyDisabledPreloads(row.requests, row.dom, profile.js);
      row.errors = [...runtimeErrors.slice(errorsAt), ...network.failures.slice(networkErrorsAt)];
      row.upstream = await upstream.end(upstreamPhase);
      if (row.errors.length) row.failures.push("Browser/runtime/network-observer errors recorded");
      const posts = row.requests.filter((r) => r.method === "POST");
      if (step.input) {
        if (posts.length !== 1 || JSON.stringify(posts[0]?.input) !== JSON.stringify(step.input)) row.failures.push("Native write missing, duplicate, or input not independently observable");
        const enhancement = profile.js ? row.formBefore?.enhancement : null;
        if (app === "nuxt" && profile.js) {
          if (!nuxtWriteEndpoint(row.formBefore, posts[0], step.path)) row.failures.push(nuxtSubmitMissing);
        } else if (app === "leptos" && profile.js) {
          if (!leptosWriteEndpoint(row, posts[0], step, evidence, lifecycle)) row.failures.push(leptosWriteMissing);
        } else {
          const endpoint = profile.js && posts[0]?.transport === "livewire" ? row.formBefore?.updatePath : enhancement?.path ?? row.formBefore?.action;
          if (!endpoint || !posts[0] || writeDestination(posts[0], { app, architecture: evidence.architecture, js: profile.js, form: row.formBefore }) !== endpoint) row.failures.push("Write did not use the independently discovered native form/update endpoint");
        }
        if (enhancement && posts[0]?.transport !== enhancement.transport) row.failures.push("Native write transport differs from its mounted enhancement");
        if (lacksLivewireWrite(evidence.steps.at(-2)?.dom, row, posts[0], { app, js: profile.js, architecture: evidence.architecture }, evidence.clock))
          row.failures.push(missingLivewireWrite);
        const allowed = step.kind === "accepted-write" ? [200, 201, 202, 204, 302, 303] : [200, 302, 303, 400, 422];
        if (!allowed.includes(posts[0]?.status)) row.failures.push("Native write returned unexpected status");
      } else if (posts.length) row.failures.push("Unexpected write");
      if (row.requests.some((r) => (r.failure || r.status === null || !r.completed) && !r.intentionallyDisabledPreload)) row.failures.push("Failed or unfinished browser requests recorded");
      if (["initial", "missing", "reset", "return"].includes(step.kind) && !row.requests.some((r) => r.path === step.path && r.method === "GET" && r.status === (step.kind === "missing" ? 404 : 200))) row.failures.push("Missing native document/error request");
      if (!step.input && (step.kind === "navigate" || !profile.js) && !row.requests.some((r) => r.method === "GET" && r.status === (step.kind === "missing" ? 404 : 200)
        && navigationDestination(r, { app, architecture: evidence.architecture, js: profile.js, form: row.formBefore }) === step.path)) row.failures.push("Missing native navigation request to the logical destination");
      if (profile.source === "fixture" && row.upstream.started !== 0) row.failures.push("Fixture source unexpectedly fetched upstream");
      if (row.upstream.pending || row.upstream.completed + row.upstream.cancelled !== row.upstream.started) row.failures.push("Upstream work still pending/unaccounted");
      row.failures.push(...upstreamReadFailures(profile.source, step, row.requests, row.upstream));
    }
    evidence.failures.push(...nativeFailures(app, profile, evidence.steps));
    evidence.failures.push(...evidence.steps.flatMap((s) => s.failures.map((f) => `${s.action.kind}: ${f}`)));
    const probePhase = await upstream.begin("mutation-probes");
    evidence.mutationProbes = await mutationProbes({ app, browser, context, page, base, profile, readback, observation });
    evidence.mutationProbes.upstream = await upstream.end(probePhase);
    evidence.failures.push(...evidence.mutationProbes.failures);
    evidence.functionalChecksPassed = evidence.steps.length === profile.steps.length && !evidence.failures.length;
    evidence.failures.push(...evidence.steps.flatMap((s) => s.lifecycleFailures.map((f) => `${s.action.kind}: ${f}`)));
    const cleanupPhase = await upstream.begin("cleanup");
    evidence.nativeCleanup = await resources.cleanup({ timeoutMs: settings.maxCleanupMs, observationMs: settings.observationMs, network,
      runtimeErrors, leptosHome: traceLeptos, svelteKit: traceSvelteKit, hotwire: traceHotwire, nuxt: traceNuxt, livewireForm: traceLivewire,
      home: usesMarkedReplacementHome(app) ? replacementHome : "/" });
    if (evidence.nativeCleanup.outcome === "observed" && lacksLivewireRetirement(evidence.nativeCleanup, evidence.steps.at(-1)?.dom,
      { app, js: profile.js, architecture: evidence.architecture }, settings.observationMs)) {
      evidence.nativeCleanup.outcome = "failed";
      evidence.nativeCleanup.failures.push(missingLivewireRetirement);
    }
    evidence.nativeCleanup.upstream = await upstream.end(cleanupPhase);
    const documentLanding = evidence.nativeCleanup.outcome === "unsupported" && evidence.nativeCleanup.retired?.owned === null
      && evidence.nativeCleanup.before?.realm !== evidence.nativeCleanup.after?.realm;
    if (evidence.nativeCleanup.after) try {
      const terminalResources = await resources.checkpoint();
      if (documentLanding) evidence.nativeCleanup.landingResources = terminalResources;
      const { before, after, navigation } = evidence.nativeCleanup, path = new URL(page.url()).pathname;
      if (traceSvelteKit) evidence.nativeCleanup.svelteKitTerminalResources = terminalResources;
      const livewireHome = traceLivewire && evidence.architecture === "livewire" && path === "/" && before?.scope
        && before.realm === after.realm && before.scope !== after.scope
        && navigation?.via === "native-header-link" && navigation.path === "/";
      if (livewireHome) evidence.nativeCleanup.livewireHomeResources = terminalResources;
      const historyHome = traceLeptos && path === "/" && before?.scope && before.realm === after.realm && before.scope !== after.scope
        && navigation?.via === "native-header-link" && navigation.path === "/" ? { clickedAt: navigation.at, seenAt: after.at } : null;
      lifecycle.recordDocument({ observer: documentLanding || traceSvelteKit || traceHotwire || livewireHome ? terminalResources.observer : randomUUID(), scope: terminalResources.scope, url: { path },
        native: await page.evaluate(nativeDOM) }, terminalResources, historyHome);
      if (documentLanding && traceCortenLanding && terminalResources.unattributedDetails?.length)
        evidence.nativeCleanup.cortenRuntimeLanding = await lifecycle.cortenResourceReceipt(terminalResources);
      if (traceHotwire) {
        evidence.nativeCleanup.hotwireHomeResources = terminalResources;
        evidence.nativeCleanup.hotwireRuntimeHome = await lifecycle.hotwireResourceReceipt(terminalResources);
      }
    } catch (error) { evidence.gaps.push(`Terminal parser observation unavailable: ${error.message}`); }
    if (!traceLeptos && !traceSvelteKit && !traceHotwire && !traceLivewire && !documentLanding && evidence.nativeCleanup.outcome !== "observed") evidence.gaps.push(...evidence.nativeCleanup.failures);
    if (!traceLeptos && !traceSvelteKit && !traceHotwire && !traceLivewire && evidence.nativeCleanup.outcome === "failed") evidence.failures.push(...evidence.nativeCleanup.failures);
  } catch (e) {
    evidence.failures.push(e.message);
    if (e instanceof LeptosSubmitTeardownError || e instanceof LivewireSubmitTeardownError || e instanceof NuxtSubmitTeardownError) {
      evidence.steps.at(-1).failures.push(e.message);
      await closeCaseContext();
    }
  }
  finally {
    if (lifecycle && !evidence.cleanup) try {
      const beforeSeal = (traceLeptos || traceSvelteKit || traceHotwire || traceLivewire) && evidence.nativeCleanup?.probe ? async () => {
        const terminal = await resources.checkpoint();
        if (traceLeptos) evidence.nativeCleanup.terminalResources = terminal;
        else if (traceHotwire) {
          evidence.nativeCleanup.hotwireSettledResources = terminal;
          evidence.nativeCleanup.hotwireRuntimeSettled = await lifecycle.hotwireResourceReceipt(terminal);
        } else if (traceLivewire) {
          evidence.nativeCleanup.livewireSettledResources = terminal;
          evidence.nativeCleanup.livewireRuntimeSettled = await lifecycle.documentResourceReceipt(terminal);
        } else {
          evidence.nativeCleanup.svelteKitSettledResources = terminal;
          evidence.nativeCleanup.svelteKitRuntimeSettled = await lifecycle.svelteKitResourceReceipt(terminal);
        }
      } : undefined;
      evidence.platformLifecycle = await lifecycle.finishObservation({ observationMs: settings.observationMs, realms: [...lifecycle.realms.keys()] }, beforeSeal);
      if (evidence.nativeCleanup?.landingResources)
        evidence.nativeCleanup.terminalResources = await resources.checkpoint();
    }
    catch (error) { evidence.failures.push(`Platform terminal observation: ${error.message}`); }
    evidence.platformLifecycle ??= lifecycle?.snapshot() ?? null;
    if (app === "nextjs" && profile.js) for (const row of evidence.steps.filter((r) => r.action.input)) {
      if (!replayActionBinding(row.formBefore?.enhancement, bindingArtifact, evidence, row, profile.key)) {
        evidence.functionalChecksPassed = false;
        row.failures.push("Next binding proof lacks its native pre-dispatch observation window");
        evidence.failures.push(`${row.action.id}: Next binding observation cannot replay`);
      }
    }
    if (traceNuxt) for (const row of evidence.steps.filter((r) => r.action.input)) {
      const posts = row.requests.filter((r) => r.method === "POST");
      if (posts.length !== 1 || !nuxtActionWriteEndpoint(row, posts[0], evidence, profile.key)) {
        evidence.functionalChecksPassed = false;
        if (!row.failures.includes(nuxtSubmitMissing)) {
          row.failures.push(nuxtSubmitMissing);
          evidence.failures.push(`${row.action.id}: ${nuxtSubmitMissing}`);
        }
      }
    }
    if (evidence.platformLifecycle) {
      evidence.platformRetirementProofs = evidence.steps.filter((s) => s.platformRetirement).map((s) => ({ action: s.action.id,
        proof: validatePlatformRetirement(evidence.platformLifecycle, { ...s.platformRetirement, observationMs: settings.observationMs }) }));
      if (evidence.nativeCleanup?.before?.realm !== evidence.nativeCleanup?.after?.realm && evidence.nativeCleanup?.navigation)
        evidence.platformCleanupProof = validatePlatformRetirement(evidence.platformLifecycle, { realm: evidence.nativeCleanup.before.realm,
          retiredAt: evidence.nativeCleanup.navigation.at, observationMs: settings.observationMs });
      if (!profile.js) evidence.noJSRequestProof = classifyNoJSRequests(evidence.platformLifecycle);
    }
    let finalNetworkDeadline, settled = false, lateHomeTail;
    if (network) {
      finalNetworkDeadline = performance.now() + settings.maxCleanupMs;
      try { await network.settle(0, finalNetworkDeadline); settled = true; }
      catch (error) { evidence.gaps.push(`Final native network observation: ${error.message}`); }
    }
    await upstream.finish();
    evidence.upstreamReconciliation = reconcileUpstream(evidence.upstreamLedger, { source: profile.source,
      actions: profile.steps.map((s) => s.id), steps: evidence.steps, observationMs: settings.observationMs });
    if (evidence.upstreamReconciliation.outcome !== "reconciled") evidence.gaps.push(...evidence.upstreamReconciliation.reasons);
    if (network) {
      await network.drain(); network.annotate(); evidence.requestLedger = structuredClone(network.rows);
      evidence.networkFailures = structuredClone(network.failures); evidence.runtimeErrors = structuredClone(runtimeErrors);
      evidence.requestLedgerEndedAt = performance.now();
      if (profile.js === true && settled && lifecycle && performance.now() < finalNetworkDeadline) {
        const binding = lateHomeBinding(evidence, lifecycle.events);
        if (binding) lateHomeTail = await lifecycle.captureLateHomeAnchor(finalNetworkDeadline, binding);
      }
    }
    if (traceLeptos || traceSvelteKit || traceHotwire) {
      const readResources = traceLeptos ? replayLeptosDocumentResources : traceHotwire ? replayHotwireDocumentResources : replaySvelteKitDocumentResources;
      documentResources = readResources(evidence, profile, settings, app);
      const cleanup = evidence.nativeCleanup;
      if (cleanup?.outcome === "failed" && documentResources.cleanup && isDeepStrictEqual(cleanup.failures, [unattributedCleanup])) {
        cleanup.outcome = "observed"; cleanup.failures = [];
      } else if (cleanup?.outcome === "observed" && cleanup.before?.realm === cleanup.after?.realm && !documentResources.cleanup) {
        cleanup.outcome = "failed";
        cleanup.failures = [traceLeptos ? "Leptos Window cleanup lacks a complete native document proof"
          : traceHotwire ? "Hotwire cleanup lacks a complete native document proof" : "SvelteKit cleanup lacks a complete native document proof"];
      }
      if (cleanup?.outcome === "failed") {
        evidence.gaps.push(...cleanup.failures); evidence.failures.push(...cleanup.failures);
      }
      if (traceHotwire && documentResources.reason) evidence.gaps.push(documentResources.reason);
      else if (!documentResources.actions.length) evidence.gaps.push(traceLeptos ? "Leptos Window registrations lack a complete native document proof"
        : "SvelteKit registrations lack a complete native document proof");
    }
    if (traceLivewire && evidence.nativeCleanup) {
      const c = evidence.nativeCleanup;
      documentResources = replayLivewireDocumentResources(evidence, profile, settings, app);
      const bound = documentResources.cleanup
        && !lacksLivewireRetirement(c, evidence.steps.at(-1)?.dom, { app, js: profile.js, architecture: evidence.architecture }, settings.observationMs);
      if (bound && c.outcome === "failed" && isDeepStrictEqual(c.failures, [unattributedCleanup])) {
        c.outcome = "observed"; c.failures = [];
      } else if (!bound && c.outcome === "observed") {
        c.outcome = "failed"; c.failures = [missingLivewireRetirement];
      }
      if (c.outcome !== "observed") evidence.gaps.push(...c.failures);
      if (c.outcome === "failed") evidence.failures.push(...c.failures);
    }
    if (!evidence.cleanup) await closeCaseContext();
    if (network) { await network.drain(); network.annotate(); evidence.harnessClosedRequestLedger = structuredClone(network.rows); }
    // The replacement proofs may check the closure suffix for contradictions,
    // but the application journal and request ledger above stay sealed.
    evidence.harnessClosedLifecycle = lifecycle?.snapshot() ?? null;
    // Derive from the sealed application journal without extending the observation.
    if (evidence.nativeCleanup?.terminalResources && evidence.nativeCleanup.landingResources) {
      const icon = capturedLandingIconSettlement(evidence, settings.maxCleanupMs);
      if (icon) evidence.nativeCleanup.landingIconSettlement = icon;
    }
    if (network && lifecycle && evidence.cleanup.contextClosed && profile.js && evidence.architecture === "corten"
      && evidence.nativeCleanup?.outcome === "unsupported")
      evidence.harnessClosedErrors = { at: performance.now(), runtime: runtimeErrors.length, network: network.failures.length };
    if (profile.js && (evidence.steps.some((row) => row.platformRetirement) || evidence.nativeCleanup?.landingResources)) {
      const proof = evidence.jsDocumentNavigationProof = replayJSReplacement(evidence, profile, settings);
      if (proof.outcome !== "proved") {
        for (const row of evidence.steps) if (row.retired?.owned === null && row.platformRetirement) evidence.gaps.push(row.retired.reason);
        if (evidence.nativeCleanup?.outcome === "unsupported") evidence.gaps.push(...evidence.nativeCleanup.failures);
        evidence.gaps.push(proof.reason);
      }
    }
    if (!profile.js && evidence.nativeCleanup?.landingResources) evidence.documentNavigationProof = replayDocumentNavigation(evidence, profile, settings);
    if (!profile.js && evidence.documentNavigationProof?.outcome !== "proved") {
      for (const row of evidence.steps) if (row.retired?.owned === null && row.platformRetirement) evidence.gaps.push(row.retired.reason);
      if (evidence.nativeCleanup?.landingResources) evidence.gaps.push(...evidence.nativeCleanup.failures, evidence.documentNavigationProof.reason);
      else if (evidence.nativeCleanup?.outcome === "unsupported") evidence.gaps.push(...evidence.nativeCleanup.failures);
    }
    evidence.requestReconciliation = reconcileRequests(evidence, evidence.documentNavigationProof, evidence.jsDocumentNavigationProof);
    if (evidence.requestReconciliation.outcome !== "reconciled") evidence.gaps.push(...evidence.requestReconciliation.reasons);
    if (lateHomeTail && evidence.cleanup.contextClosed
      && !evidence.harnessClosedLifecycle.events.slice(lateHomeTail.eventCount).some(nativeNetworkEvent)
      && isDeepStrictEqual(evidence.runtimeErrors, runtimeErrors)
      && isDeepStrictEqual(evidence.requestLedger, evidence.harnessClosedRequestLedger)) evidence.lateHomeTail = lateHomeTail;
    if (lifecycle) try { await lifecycle.close(); } catch (error) { evidence.failures.push(`Platform observer detach: ${error.message}`); }
  }
  if ((usesReplacementDocumentResources(app) || usesReplacementDocumentResources(evidence.architecture)) && profile.js) {
    if (evidence.jsDocumentNavigationProof?.replacementDocumentResources?.length !== profile.steps.length)
      evidence.gaps.push("Document resource proof unavailable");
  } else if (traceNuxt ? evidence.jsDocumentNavigationProof?.nuxtDocumentResources?.length !== profile.steps.length
    : traceAstro ? evidence.jsDocumentNavigationProof?.astroDocumentResources?.length !== profile.steps.length
    : evidence.steps.some((row) => row.resources && Object.values(row.resources.unattributed).some(Boolean)
    && !(traceLeptos || traceSvelteKit || traceHotwire || traceLivewire ? documentResources?.actions.includes(row.action.id)
      : accountsForActionResources(evidence.jsDocumentNavigationProof, row.action.id))))
    evidence.gaps.push("Native resources without provable marketplace ownership remain in the document-start ledger");
  evidence.gaps = [...new Set(evidence.gaps)];
  result.qualificationPassed = !evidence.failures.length && !evidence.gaps.length
    && cleanupObserved(evidence);
  result.outcome = evidence.failures.length ? "failed" : result.qualificationPassed ? "captured" : "unsupported";
  evidence.domChecksPassed = evidence.steps.length === profile.steps.length && evidence.steps.every((s) => s.domPassed);
  result.reason = evidence.failures[0] ?? evidence.gaps[0];
  return result;
}

export async function observedFrame(page, deadline) {
  let timer;
  try {
    await Promise.race([
      page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => resolve()))),
      new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("Native render frame not observed within the action deadline")), Math.max(0, deadline - performance.now())); }),
    ]);
  } finally { clearTimeout(timer); }
}

export async function settleSvelteKitNavigationTimer(row, resources, lifecycle, deadline, {
  now = () => performance.now(), pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
} = {}) {
  const { resourcesAtDOM: first, svelteKitRuntimeAtDOM: firstReceipt, resources: before, svelteKitRuntimeResources: receipt } = row;
  const releaseAt = svelteKitTimerReleaseAt(row, settings.observationMs);
  if (releaseAt === null || releaseAt >= deadline || now() >= deadline) return;
  const liveJournal = () => {
    const journal = lifecycle.snapshot();
    // Use the current observation boundary for the proof, not a terminal seal.
    journal.boundaries.endedAt = now();
    return journal;
  };
  const unchangedPage = (journal) => journal.observationFailures.length === 0
    && !journal.events.some((e) => e.event === "Page.navigatedWithinDocument" && e.frame === receipt.frame && e.receivedAt >= first.at);
  const initial = liveJournal();
  if (!unchangedPage(initial)
    || !replaySvelteKitDocumentSample(initial, first, firstReceipt, { start: row.dispatchStartedAt, end: before.at, settled: false })
    || !replaySvelteKitDocumentSample(initial, before, receipt, { start: first.at, end: initial.boundaries.endedAt, settled: false })) return;
  // The action timing and transient DOM sample are already recorded. Only try
  // one further checkpoint, with the same observation allowance as cleanup.
  for (let remaining; (remaining = releaseAt - now()) > 0;) await pause(Math.ceil(remaining));
  if (now() >= deadline) return;
  let timeout;
  try {
    const [after, afterReceipt] = await Promise.race([
      (async () => {
        const sample = await resources.checkpoint();
        return [sample, now() < deadline ? await lifecycle.svelteKitResourceReceipt(sample) : null];
      })(),
      new Promise((_, reject) => {
        timeout = setTimeout(() => reject(new Error("SvelteKit resource checkpoint exceeded the action deadline")), Math.ceil(deadline - now()));
      }),
    ]);
    if (now() >= deadline) return;
    const final = liveJournal();
    const reread = { sample: after, receipt: afterReceipt };
    if (final.boundaries.endedAt >= deadline || !unchangedPage(final)
      || !svelteKitTimerReleased(final, row, reread, settings.observationMs)
      || !replaySvelteKitDocumentSample(final, after, afterReceipt, { start: before.at, end: final.boundaries.endedAt, settled: true })) return;
    row.svelteKitTimerReread = reread;
  } finally { clearTimeout(timeout); }
}

async function afterNextBootstrapClock(resources, sample, deadline) {
  const timers = sample.unattributedDetails.filter((r) => r.kind === "timers");
  // The reviewed Pages bootstrap's idle callback arms a 3,800 ms one-shot
  // timeout. The call site only bounds a wait; it never excuses an active timer.
  if (sample.unattributed.timers !== 1 || timers.length !== 1
    || timers[0].source[1] !== "    at /_next/static/chunks/2341-gvujx0dq.js:1:17438") return sample;
  const until = Math.min(deadline, sample.at + 3800);
  const listeners = sample.unattributedDetails.filter((r) => r !== timers[0]);
  while (performance.now() + 100 < until) {
    await new Promise((resolve) => setTimeout(resolve, 100));
    if (performance.now() >= until) break;
    const settled = await resources.checkpoint();
    assert.ok(settled.at <= deadline && settled.realm === sample.realm && settled.scope === sample.scope
      && isDeepStrictEqual(settled.document, sample.document), "Next bootstrap resource checkpoint changed document or exceeded the action deadline");
    if (settled.at > until || !isDeepStrictEqual(settled.scopes, sample.scopes)
      || !isDeepStrictEqual(settled.unsupported, sample.unsupported)) break;
    if (isDeepStrictEqual(settled.unattributed, { ...sample.unattributed, timers: 0 })
      && isDeepStrictEqual(settled.unattributedDetails, listeners)) return settled;
    if (!isDeepStrictEqual(settled.unattributed, sample.unattributed)
      || !isDeepStrictEqual(settled.unattributedDetails, sample.unattributedDetails)) break;
  }
  return sample;
}

export async function afterHotwireRenderFrame(page, resources, sample, deadline) {
  // Keep the original checkpoint. Wait one frame for the known render callback,
  // or observe the progress element's short-lived timers until none remain.
  const frame = hotwireRenderFramePending(sample);
  let settled = sample;
  while ((frame && settled === sample) || hotwireProgressPending(settled)) {
    if (performance.now() >= deadline) throw new Error("Hotwire render checkpoint exceeded the action deadline");
    await observedFrame(page, deadline);
    settled = await resources.checkpoint();
    if (settled.at > deadline || settled.realm !== sample.realm || settled.scope !== sample.scope
      || settled.document.path !== sample.document.path) throw new Error("Hotwire render scope changed or exceeded the action deadline");
  }
  return settled;
}
