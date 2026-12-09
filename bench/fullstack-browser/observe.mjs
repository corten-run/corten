import { randomUUID } from "node:crypto";
import { evidenceEpochMs, publicURL, publicInput, sha256, transportOf } from "./contract.mjs";
import { snapshotPage } from "../marketplace/check.mjs";
import { intentionalDisabledPreload, isScriptPreload } from "../catalog/check.mjs";
import { discoverReactEndpoint } from "./bindings.mjs";
import { observeBindingLinks } from "./binding-links.mjs";
import { inspectScopedBinding } from "./scopes.mjs";
import { leptosFormEnhancement, leptosPayloadSha256, singleFetchData, svelteKitDataLimit, svelteKitDataProof, svelteKitDataType } from "./navigation.mjs";
import { NativeNetworkAudit, responseDateHash } from "./cancellations.mjs";
import { performance } from "node:perf_hooks";
import { installResourceObserver, ResourceAudit } from "./resources.mjs";
import { boundedSend, PlatformLifecycle, svelteKitDataDestination } from "./lifecycle.mjs";
import { collectBrowserDOM } from "./native-browser-dom.mjs";
import { retainBrowserDOMProjection } from "./native-responses.mjs";

export async function observedContext(browser, options, observation, role) {
  if (!observation) return browser.newContext(options);
  const row = { id: randomUUID(), role, app: observation.app, case: observation.case, source: observation.source,
    javaScriptEnabled: options.javaScriptEnabled ?? true,
    createStartedAt: evidenceEpochMs(), createdAt: null, closeStartedAt: null, closeEventAt: null, closeCompletedAt: null, absentAfter: null };
  observation.contexts.push(row);
  const context = await browser.newContext(options); row.createdAt = evidenceEpochMs();
  observation.byContext.set(context, row); observation.byRequest.set(context.request, row);
  context.on("close", () => { row.closeEventAt = evidenceEpochMs(); });
  return context;
}
export async function closeObservedContext(browser, context, observation) {
  const row = observation?.byContext.get(context);
  const closeStartedAt = performance.now();
  if (row) row.closeStartedAt = evidenceEpochMs(closeStartedAt);
  await context.close();
  const closeCompletedAt = performance.now();
  if (row) {
    row.closeCompletedAt = evidenceEpochMs(closeCompletedAt);
    row.absentAfter = !browser.contexts().includes(context);
  }
  return { closeStartedAt, closeCompletedAt };
}

export function classifyDisabledPreloads(rows, dom, javaScriptEnabled) {
  const document = rows.find((r) => r.resource === "document");
  const hasCsp = Boolean(document?.hasCsp || dom?.native?.hasMetaCsp);
  for (const r of rows) {
    const scriptPreload = dom?.native?.preloads?.some((p) => p.path === r.path && isScriptPreload(p)) ?? false;
    r.intentionallyDisabledPreload = intentionalDisabledPreload({ javaScriptEnabled, resourceType: r.resource, errorText: r.failure, scriptPreload, hasCsp });
  }
}

// No headers, cookies, transport tokens, full POST bodies or raw HTML are saved.
export function observeNetwork(page) {
  const rows = [], pending = new Set(), byRequest = new Map(), byId = new Map(), bindings = new Map(), failures = [];
  const waiters = new Set();
  const notify = () => { for (const wake of waiters) wake(); waiters.clear(); };
  let formBinding = null;
  const track = (promise) => { pending.add(promise); promise.catch((e) => failures.push(e.message)).finally(() => pending.delete(promise)); };
  page.on("request", (request) => {
    const row = { id: randomUUID(), ...publicURL(request.url()), scheme: new URL(request.url()).protocol, urlSha256: sha256(request.url()), method: request.method(), transport: transportOf(request),
      resource: request.resourceType(), status: null, completed: false, input: null, components: [], failure: null, bytes: null, bodySha256: null, type: null, encoding: null, hasCsp: false };
    rows.push(row); byRequest.set(request, row); byId.set(row.id, request); bindings.set(request, formBinding);
    if (row.method === "POST" && row.resource === "fetch" && formBinding?.leptosAction === row.path
      && formBinding.enhancement?.path === row.path) {
      try {
        const frame = request.frame();
        if (frame === page.mainFrame()) row.leptos = { documentSha256: sha256(frame.url()), at: null, payloadSha256: leptosPayloadSha256(request) };
      } catch { /* An unavailable native frame leaves the write unproved. */ }
    }
    if (row.method === "POST" && row.transport === "livewire" && formBinding?.updateUrlSha256 === row.urlSha256) {
      try {
        const frame = request.frame();
        if (frame === page.mainFrame()) row.livewireRequest = { documentSha256: sha256(frame.url()), at: null };
      } catch { /* An unavailable native frame leaves the write unproved. */ }
    }
    notify();
    track((async () => {
      let input = publicInput(request, formBinding);
      if (input === null) {
        const form = await new Response(request.postDataBuffer(), { headers: { "content-type": request.headers()["content-type"] } }).formData();
        input = { input: { email: form.get("email"), target_price: form.get("target_price") }, components: [] };
      }
      Object.assign(row, input);
    })());
  });
  page.on("requestfailed", (r) => { const row = byRequest.get(r); if (row) row.failure = r.failure()?.errorText ?? "request failed"; notify(); });
  page.on("response", (response) => {
    const row = byRequest.get(response.request());
    if (!row) return;
    row.status = response.status();
    const headers = response.headers(); row.type = headers["content-type"] ?? null; row.encoding = headers["content-encoding"] ?? "identity";
    row.hasCsp = Boolean(headers["content-security-policy"]);
    row.dateSha256 = responseDateHash(headers);
  });
  page.on("requestfinished", (request) => { track((async () => {
    const row = byRequest.get(request), response = await request.response();
    if (!row || !response) return;
    row.completed = true;
    if (row.leptos) row.leptos.at = request.timing().startTime;
    if (row.livewireRequest) row.livewireRequest.at = request.timing().startTime;
    const size = await request.sizes();
    // responseBodySize is the encoded body, not the decoded body. Header sizes
    // are Playwright's HTTP size estimate, not TLS/link-layer traffic.
    row.bytes = { encodedBody: size.responseBodySize, headers: size.responseHeadersSize, decodedBody: null };
    if (response.status() >= 300 && response.status() < 400) return;
    let body;
    try { body = await response.body(); }
    catch (error) { row.captureError = error.message; throw error; }
    row.bytes.decodedBody = body.length; row.bodySha256 = sha256(body);
    const form = bindings.get(request);
    if (form?.router?.basis === "mounted-react-router-Form" && row.resource === "fetch" && /^text\/x-script\b/.test(row.type ?? "")) {
      const data = singleFetchData(body, row.method);
      if (data) {
        row.nativeData = data;
        row.nativeProtocol = { framework: "react-router", transportAtDispatch: row.transport, form: structuredClone(form) };
        row.transport = "router";
      }
    }
    const destination = row.method === "GET" && row.status === 200 && row.resource === "fetch" && svelteKitDataType(row.type)
      && svelteKitDataDestination(request.url());
    if (destination && row.transport === (destination.path === "/" ? "fetch" : "router") && body.length <= svelteKitDataLimit) {
      try {
        const value = JSON.parse(body.toString("utf8"));
        if (value?.type !== "data" || !Array.isArray(value.nodes) || value.nodes.length > 16) return;
        const nodes = value.nodes.map((node) => node === null ? null : node?.type ?? undefined);
        const data = { framework: "sveltekit", type: value.type, nodes };
        if (svelteKitDataProof(data, body.length)) row.nativeData = data;
      } catch { /* A malformed native payload is retained, never normalized. */ }
    }
  })().finally(notify)); });
  const drain = async () => { while (pending.size) await Promise.allSettled([...pending]); await native?.drain(); };
  let native;
  return { rows, failures,
    requestId(request) { return byRequest.get(request)?.id ?? null; },
    attachCDP(cdp, lifecycle) { native = new NativeNetworkAudit(cdp, (id) => { const request = byId.get(id); return request ? { url: request.url(), startTime: request.timing().startTime } : null; },
      (receipt) => lifecycle?.events.push(receipt), { observerSession: randomUUID(), targetId: lifecycle?.target?.target ?? null }); },
    annotate() { native?.annotate(rows); },
    originatingDocument(binding) {
      return native?.originatingDocument(binding) ?? null;
    },
    takeDocumentResponse(origin) { return native?.takeDocumentResponse(origin) ?? null; },
    bindForm(form) { formBinding = form ? structuredClone(form) : null; }, drain,
    async settle(offset, deadline, requirePost = false) {
      while (performance.now() < deadline) {
        const observed = rows.slice(offset);
        if ((!requirePost || observed.some((row) => row.method === "POST")) && observed.every((row) => row.completed || row.failure)) {
          await drain();
          if (rows.slice(offset).every((row) => row.completed || row.failure)) return;
        }
        await new Promise((resolve) => {
          const wake = () => { clearTimeout(timer); waiters.delete(wake); resolve(); };
          const timer = setTimeout(wake, Math.max(0, deadline - performance.now())); waiters.add(wake);
        });
      }
      throw new Error("Native request completion not observed within the action deadline");
    } };
}

export class LeptosSubmitTeardownError extends Error {
  constructor() { super("Leptos submit observer teardown unconfirmed"); }
}

export class NuxtSubmitTeardownError extends Error {
  constructor() { super("Nuxt submit observer teardown unconfirmed"); }
}

// Only the exact mounted backend node can produce this trusted submit receipt.
// The observer is in an isolated world and never calls application code.
export async function observeNuxtSubmit(cdp, window) {
  const { executionContextId } = await boundedSend(cdp, "Page.createIsolatedWorld",
    { frameId: window.native.frame, worldName: "corten-nuxt-submit" });
  const group = `nuxt-submit-${window.id}`;
  const { object } = await boundedSend(cdp, "DOM.resolveNode",
    { backendNodeId: window.form.backendNodeId, executionContextId, objectGroup: group });
  const arm = function () {
    const form = this;
    if (!form.isConnected || document.querySelector(".marketplace__alert form") !== form) return null;
    const stop = new AbortController();
    let count = 0, at = null;
    form.addEventListener("submit", (event) => {
      count++;
      if (event instanceof SubmitEvent && event.isTrusted && event.target === form && event.submitter?.form === form)
        at = performance.timeOrigin + event.timeStamp;
    }, { capture: true, passive: true, signal: stop.signal });
    return function () { stop.abort(); return { removed: true, at: count === 1 ? at : null }; };
  };
  const call = (objectId, functionDeclaration, returnByValue) =>
    boundedSend(cdp, "Runtime.callFunctionOn", { objectId, functionDeclaration, returnByValue, silent: true, objectGroup: group });
  const release = () => boundedSend(cdp, "Runtime.releaseObjectGroup", { objectGroup: group });
  let armed;
  try { armed = await call(object.objectId, arm.toString(), false); }
  catch { throw new NuxtSubmitTeardownError(); }
  if (!armed.exceptionDetails && armed.result?.subtype === "null") { await release(); return null; }
  if (armed.exceptionDetails || !armed.result?.objectId) throw new NuxtSubmitTeardownError();
  return async () => {
    try {
      const { result, exceptionDetails } = await call(armed.result.objectId, "function(){return this()}", true);
      if (exceptionDetails || result?.value?.removed !== true) throw new NuxtSubmitTeardownError();
      return Number.isFinite(result.value.at) ? { window: window.id, form: window.form.backendNodeId, at: result.value.at } : null;
    } catch { throw new NuxtSubmitTeardownError(); }
    finally { await release().catch(() => {}); }
  };
}

export class LivewireSubmitTeardownError extends Error {
  constructor() { super("Could not confirm removal of the mounted Livewire submit observer"); }
}

export async function observeLivewireSubmit(cdp, formReceipt) {
  if (!formReceipt?.updateUrlSha256 || !formReceipt.component) return null;
  const { frameTree } = await boundedSend(cdp, "Page.getFrameTree");
  const { executionContextId: contextId } = await boundedSend(cdp, "Page.createIsolatedWorld",
    { frameId: frameTree.frame.id, worldName: "corten-livewire-submit" });
  const group = `livewire-submit-${randomUUID()}`;
  const arm = (component) => {
    const selector = ".marketplace__alert form", forms = document.querySelectorAll(selector);
    const form = forms[0], url = location.href;
    const matches = () => form instanceof HTMLFormElement && form.isConnected && location.href === url
      && document.querySelectorAll(selector).length === 1 && document.querySelector(selector) === form
      && form.method === "post" && form.closest('[wire\\:id]')?.getAttribute("wire:id") === component
      && form.getAttribute("wire:submit") === "save";
    if (forms.length !== 1 || !matches()) return null;
    const stop = new AbortController(), elapsedMs = Object.getOwnPropertyDescriptor(Event.prototype, "timeStamp").get;
    let count = 0, at = null;
    form.addEventListener("submit", (event) => {
      count++;
      const buttons = form.querySelectorAll('[type="submit"]');
      if (matches() && event instanceof SubmitEvent && event.isTrusted && event.target === form
        && buttons.length === 1 && event.submitter === buttons[0] && event.submitter.form === form)
        at = performance.timeOrigin + elapsedMs.call(event);
    }, { capture: true, passive: true, signal: stop.signal });
    return () => { stop.abort(); return { removed: true, at: count === 1 ? at : null, url }; };
  };
  const release = () => boundedSend(cdp, "Runtime.releaseObjectGroup", { objectGroup: group }).catch(() => {});
  let armed;
  try {
    armed = await boundedSend(cdp, "Runtime.evaluate", { expression: `(${arm.toString()})(${JSON.stringify(formReceipt.component)})`,
      contextId, objectGroup: group, silent: true });
  } catch { throw new LivewireSubmitTeardownError(); }
  if (!armed.exceptionDetails && armed.result?.subtype === "null") { await release(); return null; }
  if (armed.exceptionDetails || !armed.result?.objectId) throw new LivewireSubmitTeardownError();
  return async () => {
    try {
      const { result, exceptionDetails } = await boundedSend(cdp, "Runtime.callFunctionOn",
        { objectId: armed.result.objectId, functionDeclaration: "function () { return this(); }", returnByValue: true, silent: true });
      if (exceptionDetails || result?.value?.removed !== true) throw new LivewireSubmitTeardownError();
      const { at, url } = result.value;
      return Number.isFinite(at) ? { at, component: formReceipt.component, documentSha256: sha256(url) } : null;
    } catch { throw new LivewireSubmitTeardownError(); }
    finally { await release(); }
  };
}

export async function observeLeptosSubmit(page, formReceipt) {
  const expected = formReceipt?.enhancement?.documentSha256;
  if (!expected) return null;
  let cdp, objectId, possiblyArmed = false;
  const call = async (functionDeclaration) => (await boundedSend(cdp, "Runtime.callFunctionOn",
    { functionDeclaration, objectId, returnByValue: true, silent: true })).result?.value;
  const finish = async () => {
    if (!cdp) return null;
    try {
      if (!possiblyArmed) return null;
      const result = objectId && await call("function () { return this.finish(); }").catch(() => null);
      if (result?.removed !== true) throw new LeptosSubmitTeardownError();
      return result.receipt;
    } finally {
      const session = cdp;
      cdp = null;
      // Transport detach cannot prove listener removal or hold up context closure.
      void Promise.resolve().then(() => session.detach()).catch(() => {});
    }
  };
  // The page's JavaScript can rewrite both an Event instance and its main-world
  // prototype. Listen in an isolated world and read the native timestamp in flight.
  const arm = () => {
      const form = document.querySelector(".marketplace__alert form");
      if (!(form instanceof HTMLFormElement)) return null;
      const url = location.href;
      const current = () => form.isConnected && location.href === url && document.querySelector(".marketplace__alert form") === form;
      const declaration = () => {
        const action = new URL(form.action);
        return current() && action.origin === location.origin
          ? { method: form.method.toUpperCase(), path: action.pathname, action: action.href,
            endpoint: form.getAttribute("data-leptos-alert-action"), url } : null;
      };
      const observed = declaration();
      if (!observed) return null;
      const elapsedMs = Object.getOwnPropertyDescriptor(Event.prototype, "timeStamp").get;
      const timeOrigin = performance.timeOrigin;
      let count = 0, submit = null;
      const read = (event) => {
        count = Math.min(count + 1, 2);
        const declared = declaration(), buttons = form.querySelectorAll('[type="submit"]');
        if (event instanceof SubmitEvent && event.isTrusted && event.target === form
          && buttons.length === 1 && event.submitter === buttons[0] && buttons[0].form === form
          && declared?.method === observed.method && declared.action === observed.action
          && declared.endpoint === observed.endpoint && event.cancelable) submit = { event, declared, at: elapsedMs.call(event), prevented: null };
      };
      // Snapshot during propagation. The Event can acquire defaultPrevented
      // later, even after its default action has already run.
      const cancellation = (event) => {
        if (submit?.event === event && event.eventPhase === Event.BUBBLING_PHASE)
          submit.prevented = event.defaultPrevented;
      };
      form.addEventListener("submit", read, { capture: true, passive: true });
      window.addEventListener("submit", cancellation, { passive: true });
      return { observed, finish: () => {
        form.removeEventListener("submit", read, true);
        window.removeEventListener("submit", cancellation);
        const receipt = count === 1 && submit && submit.prevented !== null && current()
          ? { ...submit.declared, timeOrigin, elapsedMs: submit.at, prevented: submit.prevented } : null;
        return { removed: true, receipt };
      } };
  };
  try {
    cdp = await page.context().newCDPSession(page);
    const { frameTree } = await boundedSend(cdp, "Page.getFrameTree");
    const { executionContextId: contextId } = await boundedSend(cdp, "Page.createIsolatedWorld",
      { frameId: frameTree.frame.id, worldName: "corten-leptos-submit" });
    possiblyArmed = true; // A lost reply cannot prove these listeners were never installed.
    const { result, exceptionDetails } = await boundedSend(cdp, "Runtime.evaluate", { expression: `(${arm.toString()})()`, contextId, silent: true });
    if (!exceptionDetails && result?.subtype === "null" && result.value === null) possiblyArmed = false;
    objectId = result?.objectId;
    const observed = objectId && await call("function () { return this.observed; }");
    if (observed && sha256(observed.url) === expected && observed.method === formReceipt.method
      && observed.path === formReceipt.action && observed.endpoint === formReceipt.leptosAction) {
      const formNode = randomUUID(), formActionSha256 = sha256(observed.action);
      return { form: { ...formReceipt, enhancement: { ...formReceipt.enhancement, formNode, formActionSha256 } },
        finish: async () => {
          const receipt = await finish();
          return receipt && { formNode, formActionSha256: sha256(receipt.action), method: receipt.method,
            endpoint: receipt.endpoint, documentSha256: sha256(receipt.url), at: receipt.timeOrigin + receipt.elapsedMs,
            timeOrigin: receipt.timeOrigin, elapsedMs: receipt.elapsedMs, prevented: receipt.prevented, preventionBasis: "window-bubble" };
        } };
    }
  } catch { /* No mounted form binding. */ }
  await finish();
  return null;
}

// Read native bindings, never install a common navigation/form implementation.
export function nativeDOM(observeLivewireEndpoint = false) {
  const article = document.querySelector("article.marketplace");
  const form = document.querySelector(".marketplace__alert form");
  const wire = article ? [...article.querySelectorAll("[wire\\:id]"), ...(article.hasAttribute("wire:id") ? [article] : [])] : [];
  const ancestor = article?.parentElement?.closest("[wire\\:id]");
  if (ancestor) wire.push(ancestor);
  const scriptPaths = [...document.scripts].map((s) => s.src ? new URL(s.src).pathname : null).filter(Boolean);
  const inline = [...document.scripts].map((s) => s.textContent).join("\n");
  const next = document.getElementById("__NEXT_DATA__");
  const nextPage = next ? JSON.parse(next.textContent).page : null;
  const turbo = typeof globalThis.Turbo !== "undefined" || /@hotwired\/turbo/.test(inline) || scriptPaths.some((s) => /turbo/.test(s));
  const turboDisabled = article?.closest("[data-turbo]")?.getAttribute("data-turbo") === "false";
  const updateURI = document.querySelector("script[data-update-uri]")?.getAttribute("data-update-uri");
  const updateURL = updateURI ? new URL(updateURI, document.baseURI) : null;
  const reactProps = form && Object.keys(form).find((key) => key.startsWith("__reactProps$"));
  const reactFiber = form && Object.keys(form).find((key) => key.startsWith("__reactFiber$"));
  let router = null;
  if (typeof form?.[reactProps]?.onSubmit === "function" && form.getAttribute("data-discover") === "true") {
    for (let node = form[reactFiber], index = 0; node && index++ < 32; node = node.return) {
      if (node.type?.displayName === "Form" && node.memoizedProps?.reloadDocument !== true && node.memoizedProps?.navigate !== false
        && node.memoizedProps?.method?.toLowerCase() === "post" && globalThis.__reactRouterContext && globalThis.__reactRouterManifest?.routes) {
        const path = new URL(form.action).pathname;
        router = { basis: "mounted-react-router-Form", wirePath: path + ".data", routes: Object.keys(globalThis.__reactRouterManifest.routes),
          handlerSource: Function.prototype.toString.call(form[reactProps].onSubmit), componentSource: Function.prototype.toString.call(node.type.render) };
        break;
      }
    }
  }
  return { scriptPaths, nextPage, turbo, turboDisabled, components: [...new Set(wire.map((el) => el.getAttribute("wire:id")))],
    hasMetaCsp: Boolean(document.querySelector('meta[http-equiv="Content-Security-Policy" i]')),
    preloads: [...document.querySelectorAll('link:is([rel~="preload" i],[rel~="modulepreload" i],[rel~="prefetch" i])[href]')].map((el) => ({ rel: el.rel, as: el.as,
      ...(el.as === "fetch" ? { unconditional: !el.hasAttribute("media") } : {}),
      path: new URL(el.href).pathname, sameOrigin: new URL(el.href).origin === location.origin })),
    assets: [...document.querySelectorAll('link[rel~="stylesheet"][href],img[src]')].map((el) => ({
      type: el.localName === "link" ? "Stylesheet" : "Image", path: new URL(el.localName === "link" ? el.href : el.currentSrc || el.src).pathname,
      sameOrigin: new URL(el.localName === "link" ? el.href : el.currentSrc || el.src).origin === location.origin })),
    markers: { corten: /"corten"\s*:/.test(inline), nuxt: Boolean(document.getElementById("__NUXT_DATA__")),
      reactRouter: /__reactRouter/.test(inline), sveltekit: /__sveltekit/.test(inline), astro: Boolean(document.querySelector('meta[name="generator"][content^="Astro"]')) || scriptPaths.some((s) => /^\/_astro\/ClientRouter\.astro_/.test(s)),
      tanstack: /\$TSR|__TSR|tsr-stream/.test(inline), leptos: scriptPaths.some((s) => /leptos|hydrate/.test(s)) || /\.wasm|wasm_bindgen/.test(inline) },
    form: form ? { method: form.method.toUpperCase(), action: new URL(form.action).pathname,
      ...(form.getAttribute("data-leptos-alert-action") === "/api/marketplace-alert"
        && new URL(form.action).origin === location.origin ? { leptosAction: "/api/marketplace-alert" } : {}),
      fields: [...form.elements].map((el) => el.name).filter(Boolean),
      models: Object.fromEntries([...form.elements].filter((el) => ["email", "target_price"].includes(el.name)).map((el) => [el.name,
        [...el.attributes].find((a) => /^wire:model(?:\.|$)/.test(a.name))?.value ?? null])),
      component: form.closest("[wire\\:id]")?.getAttribute("wire:id") ?? null,
      router,
      binding: [...form.attributes].find((a) => a.name.startsWith("wire:submit"))?.name ?? (form.hasAttribute("data-patch") ? "data-patch" : null),
      turbo: form.closest("[data-turbo]")?.getAttribute("data-turbo") !== "false", encoding: form.enctype,
      updatePath: updateURL?.origin === location.origin ? updateURL.pathname : null,
      ...(observeLivewireEndpoint === true ? { livewireUpdateURL: updateURL?.origin === location.origin
        && updateURL.href === updateURL.origin + updateURL.pathname ? updateURL.href : null } : {}) } : null };
}
export async function nativeForm(page, native, app, js, cdp, inspect = true, bindingWindow = null) {
  const form = native.form;
  if (form && Object.hasOwn(form, "livewireUpdateURL")) {
    form.updateUrlSha256 = form.livewireUpdateURL ? sha256(form.livewireUpdateURL) : null;
    delete form.livewireUpdateURL;
  }
  if (form && js && app === "leptos" && native.markers?.leptos)
    form.enhancement = leptosFormEnhancement(form, page.url());
  if (form && js && inspect && app === "nextjs") {
    const observed = await observeBindingLinks(cdp, ".marketplace__alert form", page.url(), bindingWindow);
    const diagnostics = [];
    form.enhancement = observed.outcome === "observed" ? discoverReactEndpoint([observed.candidate], observed.linked, diagnostics) : null;
    form.bindingObservation = { outcome: form.enhancement ? "proved" : "unknown", reason: form.enhancement ? null
      : observed.reason ?? diagnostics[0] ?? "Emitted component/native scope effects are unsupported" };
  }
  if (form && js && inspect && ["nuxt", "tanstack-start"].includes(app)) {
    const receipt = await inspectScopedBinding(cdp, app, page.url(), form.action);
    form.enhancement = receipt.binding; form.bindingObservation = { trace: receipt.trace, reason: receipt.reason };
  }
  if (form?.router) {
    sanitizeNative(native);
    if (js && app === "react-router") form.enhancement = { path: form.action, transport: "router", basis: form.router.basis };
  }
  return form;
}
export function sanitizeNative(native) {
  const router = native.form?.router;
  if (router) for (const name of ["handler", "component"]) {
    if (typeof router[`${name}Source`] === "string") router[`${name}Sha256`] = sha256(router[`${name}Source`]);
    delete router[`${name}Source`];
  }
  return native;
}
export function architecture(app, native) {
  if (app === "nextjs") return native.nextPage?.startsWith("/marketplace/") ? "next-pages" : "unverified-next-architecture";
  if (app === "laravel") return native.components.length && native.form?.binding?.startsWith("wire:submit") ? "livewire" : "blade";
  if (app === "rails") return native.turbo && !native.turboDisabled ? "hotwire" : "rails-controller";
  const marker = { "react-router": "reactRouter", "tanstack-start": "tanstack" }[app] ?? app;
  return native.markers[marker] ? app : `unverified-${app}-architecture`;
}
async function retainedDOM(page, observation, identity) {
  try {
    const readWindow = { startedAt: evidenceEpochMs(), finishedAt: null };
    const dom = await collectBrowserDOM(page, identity);
    readWindow.finishedAt = evidenceEpochMs();
    const expected = { observer: dom.observer, ...identity, readInterval: dom.readInterval, url: dom.url };
    const responseEvidence = retainBrowserDOMProjection(observation.store, dom, expected);
    return { ...expected, readWindow, responseEvidence, page: dom.result.page, error: dom.result.error?.text ?? null,
      articleCount: dom.result.articleCount, extractionComplete: dom.result.extractionComplete };
  } catch {
    // Collector argument/URL diagnostics may include the rejected private value.
    throw new Error("Typed native DOM extraction unavailable");
  }
}

export async function visibleDOM(page, observation = null, identity = null) {
  const native = sanitizeNative(await page.evaluate(nativeDOM));
  if (observation) {
    if (!identity?.originatingResponse || !identity.scope) return { observer: randomUUID(), scope: identity?.scope ?? null, url: publicURL(page.url()), native,
      page: null, error: null, responseEvidence: null, extractionComplete: false, captureFailure: "native-document-binding-unavailable" };
    return { ...await retainedDOM(page, observation, identity), native };
  }
  const present = await page.locator("article.marketplace").count();
  return { observer: randomUUID(), scope: await page.evaluate(() => globalThis.__fullstackBrowserAudit?.checkpoint()?.scope ?? null), url: publicURL(page.url()), native,
    page: present ? await page.evaluate(snapshotPage) : null,
    error: present ? null : (await page.locator("body").innerText()).trim() };
}
export async function responseDocument(browser, response, url, observation = null, nativeResponse = null, action = null) {
  // Parse the actual initial response in a DIFFERENT, script-disabled context.
  // Fulfillment replays only these observed bytes to the parser, never oracle HTML.
  if (observation && (!Buffer.isBuffer(nativeResponse?.body) || nativeResponse.body.length > 16 * 1024 ** 2
    || nativeResponse.url !== url || sha256(nativeResponse.body) !== nativeResponse.sha256)) throw new Error("Native initial response bytes unavailable");
  const body = observation ? nativeResponse.body : await response.body(), status = observation ? nativeResponse.status : response.status();
  const context = await observedContext(browser, { javaScriptEnabled: false, serviceWorkers: "block" }, observation, "ssr-parser");
  let parserSession;
  try {
    const page = await context.newPage();
    let parserLifecycle, parserResources;
    if (observation) {
      parserSession = await context.newCDPSession(page);
      parserLifecycle = new PlatformLifecycle(parserSession, null, { javaScriptEnabled: false });
      await parserLifecycle.enable(); await parserLifecycle.enableDomains();
      parserResources = new ResourceAudit(page, parserSession, false, parserLifecycle);
    }
    await page.route("**/*", async (route) => {
      if (route.request().isNavigationRequest() && route.request().url() === url) await route.fulfill({ status, contentType: "text/html", body });
      else await route.abort();
    });
    await page.goto(url, { waitUntil: "load", timeout: 15000 });
    await page.evaluate(installResourceObserver);
    const scope = await page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint().scope);
    const before = parserResources ? await parserResources.checkpoint() : null;
    const result = { observer: randomUUID(), scope, url: publicURL(url), error: null,
      responseSha256: sha256(body), status, page: observation ? null : await page.evaluate(snapshotPage), native: sanitizeNative(await page.evaluate(nativeDOM)),
      parserScope: "Independent script-disabled response parser; styles/resources blocked, not a second application render" };
    if (observation) {
      result.context = observation.byContext.get(context).id;
      result.requestId = nativeResponse.requestId; result.responseEvidence = null;
      try {
        Object.assign(result, await retainedDOM(page, observation, { context: result.context, case: observation.case, action, scope,
          originatingResponse: { requestId: result.requestId, sha256: result.responseSha256 } }));
        const after = await parserResources.checkpoint();
        await parserLifecycle.recordDocument(result, before);
        result.parserNative = { before, after, lifecycle: parserLifecycle.snapshot() };
      } catch { result.captureFailure = "public-dom-projection-unproved"; }
    }
    return result;
  } finally { try { await parserSession?.detach(); } finally { await closeObservedContext(browser, context, observation); } }
}
