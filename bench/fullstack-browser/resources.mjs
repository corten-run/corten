import { createHash, randomUUID } from "node:crypto";
import { performance } from "node:perf_hooks";
import { probeRetainedLivewireSubmit, readLivewireForm, readRetiredDOM } from "./retired.mjs";
import { boundedSend, hotwireHomeTimers, hotwireResourceOwners, replacedRealm } from "./lifecycle.mjs";
import { leptosCleanupAction, unattributedCleanup } from "./document-navigation.mjs";

class DocumentRootNotReady extends Error {
  constructor({ realm, url }) {
    super("Current document root is not ready");
    this.realm = realm; this.url = url;
  }
}

// Installed before native scripts. It observes browser primitives, never removes
// a native listener, clears a native timer, or supplies framework cleanup.
export function installResourceObserver(mode = false) {
  if (globalThis.__fullstackBrowserAudit) return;
  const entries = [], roots = new Map(), rootIds = new WeakMap(), callbacks = new WeakMap();
  const add = EventTarget.prototype.addEventListener, remove = EventTarget.prototype.removeEventListener;
  const dispatch = EventTarget.prototype.dispatchEvent, prevent = Event.prototype.preventDefault;
  const NativeSubmit = SubmitEvent, apply = Reflect.apply, select = Element.prototype.querySelectorAll;
  const targetIds = new WeakMap(), doc = document, win = window, nav = window.navigation;
  const traceCortenLanding = mode === true, traceLeptos = mode === "leptos", traceSvelteKit = mode === "sveltekit";
  const traceNuxt = mode === "nuxt", traceLivewire = mode === "livewire";
  const documentRegistration = traceNuxt ? "nuxt-document-registration"
    : traceSvelteKit ? "sveltekit-document-registration" : "corten-resource-registration";
  const traceRegistration = (traceCortenLanding || traceLeptos || traceSvelteKit || traceNuxt || traceLivewire) && (location.pathname === "/" || location.pathname.startsWith("/marketplace/"))
    ? console.debug.bind(console) : null;
  const getConnection = traceNuxt && Object.getOwnPropertyDescriptor(Navigator.prototype, "connection")?.get;
  const connection = getConnection ? getConnection.call(navigator) : null;
  const navigationEntries = traceCortenLanding && typeof nav?.entries === "function" ? nav.entries.bind(nav) : null;
  const includes = Array.prototype.includes;
  const closest = Element.prototype.closest, getRoot = Node.prototype.getRootNode;
  const documentElement = Object.getOwnPropertyDescriptor(Document.prototype, "documentElement").get;
  const NativeElement = Element, NativeShadowRoot = globalThis.ShadowRoot;
  const shadowHost = NativeShadowRoot && Object.getOwnPropertyDescriptor(NativeShadowRoot.prototype, "host")?.get;
  const ownerDocument = Object.getOwnPropertyDescriptor(Node.prototype, "ownerDocument").get;
  const isConnected = Object.getOwnPropertyDescriptor(Node.prototype, "isConnected").get;
  const parentNode = Object.getOwnPropertyDescriptor(Node.prototype, "parentNode").get;
  const localName = Object.getOwnPropertyDescriptor(NativeElement.prototype, "localName").get;
  const namespaceURI = Object.getOwnPropertyDescriptor(NativeElement.prototype, "namespaceURI").get;
  const contains = Node.prototype.contains, matches = Element.prototype.matches;
  let targetSequence = 0;
  const documentTarget = (target, kind, type) => {
    if (traceLivewire && kind === "subscriptions" && target === doc) return "document";
    if (kind === "listeners") {
      if (target === doc) return "document";
      if (target === win) return "window";
      if (connection && target === connection && getConnection.call(navigator) === connection) return "network-information";
      if (nav && target === nav) return "navigation";
      // History listeners are still counted. A saved key or a prototype match
      // cannot bind a disposed or lookalike entry to the live navigation list.
      if (navigationEntries && type === "dispose" && includes.call(navigationEntries(), target)) return "history-entry";
    }
    if (!(target instanceof Element) || getRoot.call(target) !== doc || closest.call(target, "article.marketplace")) return null;
    if (target === documentElement.call(doc)) return "document-element";
    if (traceLivewire && kind === "listeners" && matches.call(target, "header a[href]")) return "header-link";
    return kind === "listeners" ? "connected-element" : null;
  };
  const documentShadow = (target) => {
    if (!shadowHost || !(target instanceof NativeElement)) return null;
    try {
      const root = getRoot.call(target);
      if (!(root instanceof NativeShadowRoot)) return null;
      const host = shadowHost.call(root);
      const html = documentElement.call(doc);
      // assignedSlot hides closed roots. Prove neither direct parent can slot its child:
      // a ShadowRoot is not an Element, and the standard HTML <html> cannot host a shadow root.
      if (!html || localName.call(html) !== "html" || namespaceURI.call(html) !== "http://www.w3.org/1999/xhtml"
        || parentNode.call(target) !== root || parentNode.call(host) !== html) return null;
      if (!(host instanceof NativeElement) || !isConnected.call(target) || !isConnected.call(host)
        || ownerDocument.call(target) !== doc || ownerDocument.call(root) !== doc || ownerDocument.call(host) !== doc
        || getRoot.call(target, { composed: true }) !== doc || getRoot.call(host) !== doc
        || closest.call(host, "article.marketplace") || closest.call(target, "article.marketplace")) return null;
      // A known Marketplace scope can still own the host after losing its class.
      for (const ref of roots.values()) {
        const scope = ref.deref();
        if (scope && matches.call(scope, "article") && contains.call(scope, host)) return null;
      }
      return [root, host];
    } catch { return null; } // A failed native brand/ownership read is not a binding.
  };
  const matchesDocumentTarget = (entry) => {
    if (!entry.documentTarget) return false;
    if (entry.documentTarget[2] === "one-shot-clock") return entry.active && entry.kind === "timers";
    const target = entry.target.deref();
    if (!entry.documentShadow) return documentTarget(target, entry.kind, entry.type) === entry.documentTarget[2];
    const [root, host] = entry.documentShadow, current = documentShadow(target);
    return current !== null && current[0] === root.deref() && current[1] === host.deref();
  };
  let activeScope = null, sequence = 0;
  const capture = (options) => typeof options === "boolean" ? options : Boolean(options?.capture);
  const scopeOf = (target) => {
    if (target instanceof Node) {
      const root = target instanceof Element ? target.closest("article.marketplace") : target.parentElement?.closest("article.marketplace");
      if (root) return register(root);
      for (const [id, ref] of roots) if (ref.deref()?.contains(target)) return id;
    }
    return activeScope;
  };
  const register = (root) => {
    if (!rootIds.has(root)) { const id = `${realm}:${++sequence}`; rootIds.set(root, id); roots.set(id, new WeakRef(root)); }
    return rootIds.get(root);
  };
  const realm = [...crypto.getRandomValues(new Uint32Array(4))].map((v) => v.toString(16).padStart(8, "0")).join("");
  const entry = (kind, target = null, eventType = null, oneShotClock = false, observerType = null, observerIdentity = null) => {
    const source = new Error().stack.split("\n").slice(2, 6).map((line) => line.replace(/https?:\/\/[^\s)]+/g, (value) => {
      try { const u = new URL(value); return u.pathname; } catch { return "[URL]"; }
    }));
    const tooling = source.some((line) => /InjectedScript\._setup(?:GlobalListenersRemovalDetection|HitTargetInterceptors)/.test(line));
    const value = { kind, target: target ? new WeakRef(target) : null, scope: scopeOf(target), active: true, source, tooling };
    if (eventType !== null) value.type = eventType;
    if ((traceCortenLanding || traceSvelteKit || traceLivewire) && traceRegistration && oneShotClock && !tooling && !value.scope) {
      value.documentTarget = [entries.length + 1, ++targetSequence, "one-shot-clock"];
      if (traceLivewire) traceRegistration("livewire-document-registration", ...value.documentTarget, "Timeout", observerIdentity);
      else traceRegistration(documentRegistration, ...value.documentTarget);
    }
    if (!tooling && !value.scope && (kind === "listeners" || kind === "subscriptions")) {
      const type = documentTarget(target, kind, eventType);
      const shadow = !type && kind === "listeners" ? documentShadow(target) : null;
      if (type || shadow) {
        if (!targetIds.has(target)) targetIds.set(target, ++targetSequence);
        value.documentTarget = [entries.length + 1, targetIds.get(target), type ?? "connected-element"];
        if (shadow) value.documentShadow = shadow.map((node) => new WeakRef(node));
        if ((traceCortenLanding || traceSvelteKit) && traceRegistration && type && type !== "connected-element")
          traceRegistration(documentRegistration, value.documentTarget[0], value.documentTarget[1], type);
        if (traceNuxt && traceRegistration && kind === "listeners" && type)
          traceRegistration(documentRegistration, ...value.documentTarget, eventType);
        if (traceLivewire && traceRegistration && ["document", "window", "header-link"].includes(type))
          traceRegistration("livewire-document-registration", ...value.documentTarget, observerType ?? eventType, observerIdentity);
      }
    }
    entries.push(value); return value;
  };
  const invoke = (owned, callback, receiver, args) => {
    const previous = activeScope; activeScope = owned.scope ?? scopeOf(owned.target?.deref());
    try { return Reflect.apply(callback, receiver, args); } finally { activeScope = previous; }
  };
  EventTarget.prototype.addEventListener = function(type, callback, options) {
    if (!callback || options?.signal?.aborted) return Reflect.apply(add, this, [type, callback, options]);
    let targets = callbacks.get(callback); if (!targets) callbacks.set(callback, targets = new WeakMap());
    let bindings = targets.get(this); if (!bindings) targets.set(this, bindings = new Map());
    const key = JSON.stringify([String(type), capture(options)]);
    // Native signal abort algorithms run even when an earlier abort listener
    // suppresses our event receipt. Do not reuse that removed registration.
    if (bindings.get(key)?.signal?.aborted) bindings.get(key).release();
    if (bindings.has(key)) return Reflect.apply(add, this, [type, bindings.get(key).wrapped, options]);
    const signal = options?.signal, once = Boolean(options?.once);
    const owned = entry("listeners", this, String(type));
    if (traceLeptos && traceRegistration && owned.documentTarget?.[2] === "window" && ["click", "popstate"].includes(type)) {
      owned.leptosEvent = type;
      traceRegistration("leptos-window-registration", realm, ...owned.documentTarget, type, capture(options), once, Boolean(signal));
    }
    owned.signal = signal;
    const binding = { owned, signal, wrapped: null, release: null };
    const aborted = () => { if (signal.aborted) release(); };
    const release = () => {
      owned.active = false;
      if (bindings.get(key) === binding) bindings.delete(key);
      if (signal) Reflect.apply(remove, signal, ["abort", aborted]);
    };
    binding.release = release;
    const wrapped = function(...args) {
      if (once) release();
      return typeof callback === "function" ? invoke(owned, callback, this, args) : invoke(owned, callback.handleEvent, callback, args);
    };
    binding.wrapped = wrapped; bindings.set(key, binding);
    if (signal) Reflect.apply(add, signal, ["abort", aborted, { once: true }]);
    try { return Reflect.apply(add, this, [type, wrapped, options]); }
    catch (e) { release(); throw e; }
  };
  EventTarget.prototype.removeEventListener = function(type, callback, options) {
    const bindings = callback && callbacks.get(callback)?.get(this), key = JSON.stringify([String(type), capture(options)]);
    const binding = bindings?.get(key);
    const value = Reflect.apply(remove, this, [type, binding?.wrapped ?? callback, options]);
    binding?.release(); return value;
  };
  const timerFamilies = { clock: new Map(), animation: new Map(), idle: new Map() };
  for (const [start, stop, repeat] of [["setTimeout", "clearTimeout", false], ["setInterval", "clearInterval", true],
    ["requestAnimationFrame", "cancelAnimationFrame", false], ["requestIdleCallback", "cancelIdleCallback", false]]) {
    const original = globalThis[start], cancel = globalThis[stop];
    if (!original) continue;
    const timers = timerFamilies[start.includes("Animation") ? "animation" : start.includes("Idle") ? "idle" : "clock"];
    globalThis[start] = function(callback, ...args) {
      const delay = args[0] === undefined ? 0 : args[0];
      const clock = traceLivewire ? delay === 0 || delay === 150 || delay === 200
        : traceSvelteKit ? args[0] === 0 || args[0] === 100 || args[0] === 3600000 : args[0] === 65;
      const owned = entry("timers", null, null, start === "setTimeout" && clock && typeof callback === "function", null, traceLivewire ? delay : null); let id;
      const wrapped = typeof callback === "function" ? function(...values) {
        if (!repeat) { owned.active = false; timers.delete(id); }
        return invoke(owned, callback, this, values);
      } : callback;
      if (typeof callback !== "function") owned.unobservable = "string timer callback cannot propagate ownership";
      try { id = Reflect.apply(original, this, [wrapped, ...args]); timers.set(id, owned); return id; }
      catch (e) { owned.active = false; throw e; }
    };
    globalThis[stop] = function(id) { const owned = timers.get(id); if (owned) owned.active = false; timers.delete(id); return Reflect.apply(cancel, this, [id]); };
  }
  const fetch = globalThis.fetch;
  globalThis.fetch = function(...args) {
    const owned = entry("pendingTasks");
    try { return Reflect.apply(fetch, this, args).then((value) => { owned.active = false; return value; }, (e) => { owned.active = false; throw e; }); }
    catch (e) { owned.active = false; throw e; }
  };
  const queue = globalThis.queueMicrotask;
  globalThis.queueMicrotask = function(callback) {
    const owned = entry("pendingTasks");
    return queue(() => { owned.active = false; return invoke(owned, callback, undefined, []); });
  };
  for (const name of ["MutationObserver", "ResizeObserver", "IntersectionObserver"]) {
    const Original = globalThis[name]; if (!Original) continue;
    const owners = new WeakMap(), observe = Original.prototype.observe, disconnect = Original.prototype.disconnect, unobserve = Original.prototype.unobserve;
    globalThis[name] = new Proxy(Original, { construct(Target, args, newTarget) {
      const state = { targets: new WeakMap(), subscriptions: new Set() };
      const callback = args[0];
      if (typeof callback !== "function") return Reflect.construct(Target, args, newTarget);
      const observer = Reflect.construct(Target, [function(...values) {
        const scopes = new Set(values[0].map((record) => scopeOf(record.target)));
        const previous = activeScope; activeScope = scopes.size === 1 ? [...scopes][0] : null;
        try { return Reflect.apply(callback, this, values); } finally { activeScope = previous; }
      }, ...args.slice(1)], newTarget);
      owners.set(observer, state); return observer;
    } });
    Original.prototype.observe = function(target, ...args) {
      const state = owners.get(this);
      const value = Reflect.apply(observe, this, [target, ...args]);
      if (state) {
        let owned = state.targets.get(target);
        if (!owned || traceLivewire && !owned.active) {
          if (owned) state.subscriptions.delete(owned);
          if (traceLivewire && target === doc) state.identity ??= ++targetSequence;
          owned = entry("subscriptions", target, null, false, name, state.identity ?? null);
          state.targets.set(target, owned); state.subscriptions.add(owned);
        }
        else if (!owned.active) delete owned.documentTarget; // A new observation cannot reuse a released registration.
        owned.active = true;
      }
      return value;
    };
    if (unobserve) Original.prototype.unobserve = function(target) {
      const value = Reflect.apply(unobserve, this, [target]), owned = owners.get(this)?.targets.get(target);
      if (owned) owned.active = false;
      return value;
    };
    Original.prototype.disconnect = function() {
      const value = Reflect.apply(disconnect, this, []);
      for (const owned of owners.get(this)?.subscriptions ?? []) owned.active = false;
      return value;
    };
  }
  for (const name of ["EventSource", "WebSocket", "Worker", "SharedWorker"]) {
    const Original = globalThis[name]; if (!Original) continue;
    const owners = new WeakMap();
    globalThis[name] = new Proxy(Original, { construct(Target, args, newTarget) {
      const value = Reflect.construct(Target, args, newTarget), owned = entry("connections"); owners.set(value, owned);
      Reflect.apply(add, value.port ?? value, ["close", () => { owned.active = false; }, { once: true }]);
      return value;
    } });
    const method = name.includes("Worker") ? "terminate" : "close", original = Original.prototype[method];
    if (original && name !== "WebSocket") Original.prototype[method] = function(...args) { const result = Reflect.apply(original, this, args); const owned = owners.get(this); if (owned) owned.active = false; return result; };
  }
  const send = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function(...args) {
    const owned = entry("pendingTasks");
    Reflect.apply(add, this, ["loadend", () => { owned.active = false; }, { once: true }]);
    try { return Reflect.apply(send, this, args); } catch (e) { owned.active = false; throw e; }
  };
  const counts = (scope, tooling = false, details) => {
    const result = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
    for (const owned of entries) {
      if (owned.signal?.aborted) owned.active = false;
      if (!owned.active) continue;
      if (owned.tooling !== tooling) continue;
      const target = owned.target?.deref();
      if (owned.target && !target) continue;
      owned.scope ??= scopeOf(target);
      if (!tooling && owned.scope !== scope) continue;
      result[owned.kind]++;
      if (details) {
        const detail = { kind: owned.kind, source: owned.source };
        if (matchesDocumentTarget(owned)) detail.documentTarget = [...owned.documentTarget];
        if (owned.leptosEvent) detail.leptosEvent = owned.leptosEvent;
        details.push(detail);
      }
    }
    return result;
  };
  let astroAnnouncements, nextAstroAnnouncement = 0;
  const audit = {
    astroRoute() {
      const announcer = doc.querySelector(".astro-route-announcer[aria-live=assertive]"), root = documentElement.call(doc);
      if (!announcer || !root) return { realm, announcement: null, settled: false };
      // Keep a primitive identity without giving the replaced body a new owner.
      astroAnnouncements ??= new WeakMap();
      if (!astroAnnouncements.has(announcer)) astroAnnouncements.set(announcer, ++nextAstroAnnouncement);
      return { realm, announcement: astroAnnouncements.get(announcer), settled: Boolean(announcer.textContent.trim()
        && CSS.supports("selector(:active-view-transition)") && !matches.call(root, ":active-view-transition")
        && !root.hasAttribute("data-astro-transition") && !root.hasAttribute("data-astro-transition-fallback")) };
    },
    checkpoint(allowRootNotReady = false) {
      const html = documentElement.call(doc);
      if (!html && allowRootNotReady) return { rootNotReady: { realm, url: location.href } };
      const root = document.querySelector("article.marketplace") ?? document.body; const scope = root ? register(root) : null;
      const scopes = [...roots].map(([id, ref]) => ({ scope: id, connected: ref.deref()?.isConnected ?? false, owned: counts(id) }));
      const tooling = { basis: "Observed Playwright InjectedScript setup call stacks", owned: counts(null, true) };
      const unattributedDetails = [], unattributed = counts(null, false, unattributedDetails);
      return { realm, scope, document: { path: location.pathname, locale: html.lang }, scopes, tooling,
        unattributed, unattributedDetails,
        unsupported: entries.filter((e) => e.active && e.unobservable).map((e) => e.unobservable) };
    },
    probe(scope) {
      const root = roots.get(scope)?.deref(); if (!root) throw new Error("Retired DOM is unavailable for an event probe");
      if (root.isConnected) throw new Error("Native navigation did not retire the original marketplace root");
      const before = root.outerHTML, dispatched = [];
      for (const owned of entries.filter((e) => e.active && e.kind === "listeners" && e.scope === scope)) {
        const target = owned.target?.deref(); if (!target) continue;
        const event = new Event(owned.type, { cancelable: true }); event.preventDefault(); target.dispatchEvent(event); dispatched.push(owned.type);
      }
      root.dispatchEvent(new CustomEvent("retired-page-event"));
      let windowEvents;
      if (traceLeptos) {
        const click = new MouseEvent("click", { cancelable: true }); click.preventDefault();
        win.dispatchEvent(click);
        win.dispatchEvent(new PopStateEvent("popstate", { state: history.state }));
        windowEvents = ["click", "popstate"];
      }
      return { before, after: root.outerHTML, dispatched, owned: counts(scope), windowEvents };
    },
    probeSubmit(scope, root, form) {
      const requireDetached = () => {
        const forms = apply(select, root, [".marketplace__alert form"]);
        if (roots.get(scope)?.deref() !== root || apply(isConnected, root, []) || forms.length !== 1
          || forms[0] !== form || apply(isConnected, form, []))
          throw new Error("Retired Livewire form is not the exact detached element");
      };
      requireDetached();
      const probe = audit.probe(scope);
      requireDetached();
      const event = new NativeSubmit("submit", { bubbles: true, cancelable: true });
      apply(prevent, event, []);
      apply(dispatch, form, [event]);
      return { probe, submitted: root.outerHTML };
    },
    root(scope) { return roots.get(scope)?.deref() ?? null; },
  };
  Object.defineProperty(globalThis, "__fullstackBrowserAudit", { value: traceLivewire ? Object.freeze(audit) : audit,
    configurable: false, writable: false });
}

export const leptosResourceObserverSource = `(${installResourceObserver.toString().replaceAll("\r\n", "\n")})("leptos");`;

export const nuxtResourceObserverSource = `(${installResourceObserver.toString().replaceAll("\r\n", "\n")})("nuxt");`;

export const livewireResourceObserverSource = `(${installResourceObserver.toString().replaceAll("\r\n", "\n")})("livewire");`;

function installHotwireResourceObserver(install, roles) {
  const registrations = new Map(), doc = document, win = window;
  const get = Object.getOwnPropertyDescriptor;
  const own = (object, key) => object == null ? undefined : get(object, key)?.value;
  const read = (object, path) => path.reduce(own, object);
  const paths = roles.map(([, , field]) => field.split("."));
  const debug = console.debug;
  let pending, turbo, stimulus;
  // The ordinary observer binds this private trace sink during installation.
  // Its synchronous debug row links a WeakRef to the native registration id.
  console.debug = function (...args) {
    const [event, registration, , target] = args;
    if (pending && event === "sveltekit-document-registration" && target === pending.target
      && Number.isSafeInteger(registration) && registration > 0 && registrations.size < 64)
      registrations.set(registration, { target, type: pending.type, identity: new WeakRef(pending.identity) });
    return Reflect.apply(debug, this, args);
  };
  try { install("sveltekit"); } finally { console.debug = debug; }
  const targetKind = (target) => target === win ? "window" : target === doc ? "document"
    : target === doc.documentElement ? "document-element" : null;
  function begin(target, type, identity) {
    const previous = pending, kind = targetKind(target);
    pending = kind && identity && ["object", "function"].includes(typeof identity) ? { target: kind, type, identity } : null;
    return previous;
  }
  const add = EventTarget.prototype.addEventListener;
  EventTarget.prototype.addEventListener = function (...args) {
    const previous = begin(this, args[0], args[1]);
    try { return Reflect.apply(add, this, args); } finally { pending = previous; }
  };
  const watch = MutationObserver.prototype.observe;
  MutationObserver.prototype.observe = function (...args) {
    const previous = begin(args[0], null, this);
    try { return Reflect.apply(watch, this, args); } finally { pending = previous; }
  };
  const audit = win.__fullstackBrowserAudit, checkpoint = audit.checkpoint;
  Object.defineProperty(audit, "checkpoint", { configurable: false, writable: false, value: function (allowRootNotReady) {
    const sample = checkpoint(allowRootNotReady);
    if (!sample.scope || !sample.unattributedDetails.length) return sample;
    const session = read(win, ["Turbo", "session"]), app = own(win, "Stimulus");
    if (!turbo && session && typeof session === "object") turbo = new WeakRef(session);
    if (!stimulus && app && typeof app === "object") stimulus = new WeakRef(app);
    const root = audit.root(sample.scope);
    const frames = root?.isConnected && root.matches("article.marketplace") ? root.querySelectorAll("turbo-frame#marketplace-alert") : [];
    const owners = { turbo: session === turbo?.deref() ? session : null, stimulus: app === stimulus?.deref() ? app : null,
      frame: frames.length === 1 && frames[0].isConnected ? own(frames[0], "delegate") : null };
    const live = paths.map(([owner, ...path]) => read(owners[owner], path));
    const claims = [];
    for (const detail of sample.unattributedDetails) {
      const registration = detail.documentTarget?.[0], saved = registrations.get(registration), identity = saved?.identity.deref();
      if (!identity) continue;
      const matches = roles.flatMap(([target, type], i) => saved.target === target && saved.type === type && identity === live[i] ? [i] : []);
      if (matches.length === 1) claims.push([registration, matches[0]]);
    }
    return { ...sample, hotwireOwnerClaims: claims };
  } });
}

export const hotwireResourceObserverSource = `(${installHotwireResourceObserver.toString().replaceAll("\r\n", "\n")})(`
  + `${installResourceObserver.toString().replaceAll("\r\n", "\n")}, ${JSON.stringify(hotwireResourceOwners)});`;

export async function observeRetiredLivewireSubmit(page, dispatch) {
  const session = await page.context().newCDPSession(page);
  let stopped, deadline, submitHit = false;
  session.on("Debugger.paused", (event) => {
    submitHit ||= event.reason === "EventListener" && event.data?.eventName === "listener:submit";
    // Chromium stops before a callback, including one behind a closed slot.
    // Abort this dispatch before the retained handler runs or removes itself.
    stopped ??= boundedSend(session, "Debugger.resume", { terminateOnResume: true }).then(() => true, () => false);
  });
  try {
    await boundedSend(session, "Debugger.enable");
    await boundedSend(session, "DOMDebugger.setEventListenerBreakpoint", { eventName: "submit" });
    let result;
    try {
      result = await Promise.race([dispatch(), new Promise((_, reject) => {
        deadline = setTimeout(() => reject(new Error("Retired Livewire submit observation deadline exceeded")), 5000);
      })]);
    } catch (error) {
      if (!stopped) throw error;
    }
    if (stopped) {
      if (!await stopped) throw new Error("Could not stop the paused Livewire submit probe");
      throw new Error(submitHit ? "Retired Livewire probe reached a submit handler"
        : "Retired Livewire submit probe stopped at an unrelated debugger pause");
    }
    return result;
  } finally {
    clearTimeout(deadline);
    await session.detach();
  }
}

export class ResourceAudit {
  constructor(page, cdp, javaScriptEnabled, lifecycle = null) {
    this.page = page; this.cdp = cdp; this.javaScriptEnabled = javaScriptEnabled; this.events = [];
    this.lifecycle = lifecycle;
    cdp.on("Runtime.executionContextDestroyed", (event) => this.events.push({ kind: "execution-context-destroyed", id: event.executionContextId }));
    cdp.on("Runtime.executionContextsCleared", () => this.events.push({ kind: "execution-contexts-cleared" }));
  }
  async checkpoint(allowRootNotReady = false) {
    let observed = await this.page.evaluate((allow) => globalThis.__fullstackBrowserAudit?.checkpoint(allow) ?? null, allowRootNotReady);
    if (!observed && !this.javaScriptEnabled) {
      await this.page.evaluate(installResourceObserver);
      observed = await this.page.evaluate((allow) => globalThis.__fullstackBrowserAudit.checkpoint(allow), allowRootNotReady);
    }
    if (!observed) throw new Error("Document-start resource instrumentation absent");
    if (observed.rootNotReady) throw new DocumentRootNotReady(observed.rootNotReady);
    if (this.lifecycle) await this.lifecycle.bindRealm(observed.realm);
    const sample = { observer: randomUUID(), at: performance.now(), scriptExecutionEnabled: this.javaScriptEnabled, nativeContextEvents: [...this.events], ...observed };
    if (this.lifecycle?.leptosRegistrations) await this.lifecycle.captureLeptosBootstrap(sample);
    return sample;
  }
  async retain(observation) {
    if (!observation.scope) return null;
    return this.page.evaluateHandle((scope) => globalThis.__fullstackBrowserAudit.root(scope), observation.scope);
  }
  retired(before, after) {
    if (!before?.scope || before.scope === after.scope) return null;
    if (before.realm !== after.realm) return replacedRealm(before, after);
    const found = after.scopes.find((s) => s.scope === before.scope);
    return { scope: before.scope, owned: found?.owned ?? null, connected: found?.connected ?? null, basis: "Document-start native primitive ledger", probeAvailable: Boolean(found) };
  }
  async cleanup({ timeoutMs, observationMs, network, runtimeErrors, leptosHome = false, svelteKit = false, hotwire = false, nuxt = false, livewireForm = false, home = "/" }) {
    const evidence = { outcome: "failed", before: null, navigation: null, retired: null, probe: null, after: null, failures: [] };
    let handle, livewireHandle;
    const offset = network.rows.length;
    let probeOffset = null;
    const hash = (value) => createHash("sha256").update(value).digest("hex");
    const observeForm = async (expected) => {
      try {
        const state = await handle.evaluate(readLivewireForm, { form: livewireHandle, expected });
        return state && { ...state, scope: evidence.before.scope, at: performance.now() };
      } catch { return null; }
    };
    try {
      evidence.before = await this.checkpoint();
      if (svelteKit) evidence.svelteKitRuntimeBefore = await this.lifecycle.svelteKitResourceReceipt(evidence.before);
      if (hotwire) evidence.hotwireRuntimeBefore = await this.lifecycle.hotwireResourceReceipt(evidence.before);
      if (nuxt) evidence.nuxtRuntimeBefore = await this.lifecycle.documentResourceReceipt(evidence.before);
      if (livewireForm) evidence.livewireRuntimeBefore = await this.lifecycle.documentResourceReceipt(evidence.before);
      handle = await this.retain(evidence.before);
      if (!handle) throw new Error("No native marketplace scope remains to retire");
      const anchor = this.page.locator(`header a[href=${JSON.stringify(home)}]`).first();
      if (!await anchor.count()) throw new Error("No native navigation-away link is available for cleanup");
      const from = this.page.url();
      const destination = URL.parse(home, from);
      if (home !== "/" && !destination) throw new Error("Wrong native Marketplace cleanup destination");
      const document = evidence.before.document;
      let leptosAction;
      if (leptosHome) {
        const action = leptosCleanupAction(from, document);
        // Missing form evidence must refuse same-document cleanup but does not
        // replace an independently proved document destruction.
        if (action) try {
          leptosAction = await handle.evaluate(readRetiredDOM, { ...document, leptos: { document: from, action, connected: true } });
          evidence.leptosBeforeActionSha256 = hash(leptosAction);
        } catch { /* The detached read below requires the connected observation. */ }
      }
      if (livewireForm) {
        livewireHandle = await handle.$(".marketplace__alert form").catch(() => null);
        evidence.livewireForm = { before: livewireHandle ? await observeForm(null) : null };
      }
      evidence.navigation = { via: "native-header-link", path: destination?.pathname ?? "/", at: performance.now() };
      await anchor.click(this.javaScriptEnabled ? {} : { timeout: timeoutMs });
      const deadline = (this.javaScriptEnabled ? performance.now() : evidence.navigation.at) + timeoutMs;
      const landingDeadline = evidence.navigation.at + timeoutMs;
      let after, pendingRealm;
      while (performance.now() < (pendingRealm ? landingDeadline : deadline)) {
        try {
          const sample = await this.checkpoint(true);
          if (pendingRealm) {
            if (performance.now() >= landingDeadline) throw new Error("Cleanup landing document root unavailable before deadline");
            if (sample.realm !== pendingRealm || sample.document.path !== evidence.navigation.path) throw new Error("Cleanup landing document changed before root readiness");
          }
          after = sample;
          if (after.realm !== evidence.before.realm) break;
          if (!await handle.evaluate((root) => root.isConnected)) {
            // The root can detach between the snapshot and the handle read.
            if (after.scopes.find((s) => s.scope === evidence.before.scope)?.connected !== false) after = await this.checkpoint(true);
            break;
          }
        } catch (e) {
          if (e instanceof DocumentRootNotReady) {
            if (e.realm === evidence.before.realm || e.url !== destination?.href
              || (pendingRealm && e.realm !== pendingRealm)) throw new Error("Cleanup landing document changed before root readiness");
            pendingRealm = e.realm; after = undefined;
          } else if (!e.message.includes("Execution context was destroyed")) throw e;
        }
        await new Promise((r) => setTimeout(r, 25));
      }
      if (pendingRealm && !after) throw new Error("Cleanup landing document root unavailable before deadline");
      evidence.after = after;
      if (livewireForm && after?.realm === evidence.before.realm)
        evidence.livewireRuntimeAfter = await this.lifecycle.documentResourceReceipt(after);
      evidence.retired = this.retired(evidence.before, after);
      if (svelteKit && after?.realm === evidence.before.realm)
        evidence.svelteKitRuntimeAfter = await this.lifecycle.svelteKitResourceReceipt(after);
      if (!evidence.retired?.probeAvailable) {
        if (evidence.retired && evidence.before.realm !== after?.realm) {
          // Commit proves replacement, not completion of the landing document's parser work.
          await this.page.waitForLoadState("load", { timeout: Math.max(1, landingDeadline - performance.now()) });
          const refreshNoJSScope = !this.javaScriptEnabled && !after.scope;
          if (this.javaScriptEnabled || refreshNoJSScope) {
            if (refreshNoJSScope && performance.now() >= landingDeadline) throw new Error("Cleanup landing exceeded the request deadline");
            const loaded = await this.checkpoint();
            if (refreshNoJSScope && loaded.at > landingDeadline) throw new Error("Cleanup landing exceeded the request deadline");
            if (loaded.realm !== after.realm || !loaded.scope || (refreshNoJSScope && loaded.document.path !== evidence.navigation.path))
              throw new Error("Cleanup landing scope changed or is unavailable at load");
            evidence.after = loaded;
            evidence.retired = this.retired(evidence.before, loaded);
          }
          await network.settle(offset, landingDeadline);
          const settledAt = performance.now();
          if (settledAt > landingDeadline) throw new Error("Cleanup landing exceeded the request deadline");
          if (home !== "/" && this.page.url() !== destination?.href) throw new Error("Wrong native Marketplace cleanup destination");
          evidence.landingSettledAt = settledAt;
        }
        if (this.lifecycle && evidence.before.realm !== after?.realm) evidence.platformProbe = await this.lifecycle.probeRealm(evidence.before.realm);
        evidence.outcome = "unsupported";
        throw new Error(evidence.retired?.reason ?? "Native navigation did not retire the marketplace scope");
      }
      if (leptosHome && after.realm === evidence.before.realm) {
        // A same-document navigation can inherit the previous document's
        // networkidle state. Leptos renders the shelf after its own read.
        const remaining = Math.floor(landingDeadline - performance.now());
        const notReady = "Leptos Home scope changed or not ready before the cleanup deadline";
        if (remaining < 1) throw new Error(notReady);
        await this.page.locator("main ul.item-list__list").waitFor({ state: "visible", timeout: remaining });
        await network.settle(offset, landingDeadline);
        const settled = await this.checkpoint();
        if (settled.at > landingDeadline || settled.document.path !== evidence.navigation.path
          || settled.realm !== after.realm || settled.scope !== after.scope
          || this.retired(evidence.before, settled)?.connected !== false) throw new Error(notReady);
        evidence.after = settled;
      }
      if (hotwire && after.realm === evidence.before.realm) {
        // Turbo can update Home before a second fetch has finished. A past
        // Document networkidle state cannot settle that same-document work.
        evidence.hotwireDetachedResources = after;
        const clocks = hotwireHomeTimers(after);
        if (clocks?.hidden) evidence.hotwireRuntimeHidden = await this.lifecycle.hotwireResourceReceipt({
          ...after, unattributedDetails: [clocks.hidden],
        });
        const release = clocks?.prefetchReleaseAt ?? null;
        if (release !== null) {
          if (release >= landingDeadline) throw new Error("Hotwire prefetch clock exceeded the cleanup deadline");
          const delay = Math.ceil(release - performance.now());
          if (delay > 0) await new Promise((resolve) => setTimeout(resolve, delay));
        }
        await network.settle(offset, landingDeadline);
        const settled = await this.checkpoint();
        if (settled.at > landingDeadline || after.document.path !== "/" || settled.document.path !== "/"
          || settled.realm !== after.realm || settled.scope !== after.scope
          || this.retired(evidence.before, settled)?.connected !== false)
          throw new Error("Hotwire Home scope changed or exceeded the cleanup deadline");
        evidence.after = settled;
        evidence.hotwireRuntimeAfter = await this.lifecycle.hotwireResourceReceipt(settled);
      }
      evidence.detachedAt = performance.now();
      await this.page.waitForLoadState("networkidle"); await network.drain();
      evidence.released = await this.checkpoint();
      if (svelteKit) evidence.svelteKitRuntimeReleased = await this.lifecycle.svelteKitResourceReceipt(evidence.released);
      if (hotwire) evidence.hotwireRuntimeReleased = await this.lifecycle.hotwireResourceReceipt(evidence.released);
      if (livewireForm) evidence.livewireRuntimeReleased = await this.lifecycle.documentResourceReceipt(evidence.released);
      evidence.retired = this.retired(evidence.before, evidence.released);
      if (evidence.livewireForm?.before) evidence.livewireForm.released = await observeForm(evidence.livewireForm.before.component);
      probeOffset = network.rows.length;
      const errorsAt = runtimeErrors.length;
      const livewireProbe = evidence.livewireForm?.before
        ? await observeRetiredLivewireSubmit(this.page, () =>
          handle.evaluate(probeRetainedLivewireSubmit, { form: livewireHandle, scope: evidence.before.scope })) : null;
      const probe = livewireProbe?.probe
        ?? await this.page.evaluate((scope) => globalThis.__fullstackBrowserAudit.probe(scope), evidence.before.scope);
      evidence.probe = { observer: randomUUID(), scope: evidence.before.scope, kind: "retired-page-event", at: performance.now(),
        beforeSha256: hash(probe.before), immediateSha256: hash(probe.after), dispatched: probe.dispatched, owned: probe.owned };
      if (livewireProbe) {
        if (livewireProbe.submitted !== probe.after) throw new Error("Retired Livewire submit changed the detached markup");
        evidence.probe.livewireSubmit = true;
        evidence.probe.livewireNativeHandlerAbsent = true;
      }
      if (probe.windowEvents) evidence.probe.windowEvents = probe.windowEvents;
      await new Promise((r) => setTimeout(r, observationMs)); await network.drain();
      if (evidence.livewireForm?.before) evidence.livewireForm.final = await observeForm(evidence.livewireForm.before.component);
      const html = await handle.evaluate((root) => root.outerHTML);
      try {
        const sameDocumentLeptos = leptosHome && evidence.released.realm === evidence.before.realm;
        if (sameDocumentLeptos && !leptosAction) throw new Error("Connected Leptos form declaration unavailable");
        const metadata = sameDocumentLeptos ? { ...document, leptos: { document: from, action: leptosAction } }
          : livewireForm ? { ...document, livewireForm: true } : document;
        const { leptosActionHref, ...dom } = await handle.evaluate(readRetiredDOM, metadata);
        evidence.dom = { observer: randomUUID(), scope: evidence.before.scope, ...dom,
          ...(sameDocumentLeptos ? { leptosActionSha256: hash(leptosActionHref) } : {}) };
      } catch (error) { evidence.domError = error.message; }
      evidence.probe.afterSha256 = hash(html); evidence.probe.afterAt = performance.now();
      const final = await this.checkpoint();
      if (probe.windowEvents || hotwire || livewireForm) evidence.probe.resources = final;
      if (hotwire) evidence.probe.hotwireRuntime = await this.lifecycle.hotwireResourceReceipt(final);
      if (livewireForm) evidence.probe.livewireRuntime = await this.lifecycle.documentResourceReceipt(final);
      evidence.probe.afterResources = final.scopes.find((s) => s.scope === evidence.before.scope)?.owned ?? null;
      evidence.probe.requests = structuredClone(network.rows.slice(probeOffset)); evidence.probe.errors = runtimeErrors.slice(errorsAt);
      if (!evidence.retired.owned || Object.values(evidence.retired.owned).some(Boolean) || Object.values(probe.owned).some(Boolean) || !evidence.probe.afterResources || Object.values(evidence.probe.afterResources).some(Boolean)) throw new Error("Retired native scope still owns browser resources");
      if (evidence.probe.beforeSha256 !== evidence.probe.immediateSha256 || evidence.probe.beforeSha256 !== evidence.probe.afterSha256) throw new Error("Retired native DOM changed after event probe");
      if (evidence.probe.requests.length || evidence.probe.errors.length) throw new Error("Retired native event probe produced network work/errors");
      if (Object.values(evidence.after.unattributed).some(Boolean) || evidence.after.unsupported.length) throw new Error(unattributedCleanup);
      evidence.outcome = "observed";
    } catch (e) { evidence.failures.push(e.message); }
    finally {
      await network.drain(); network.annotate?.();
      evidence.requests = structuredClone(network.rows.slice(offset, probeOffset ?? network.rows.length));
      if (livewireHandle) await livewireHandle.dispose().catch(() => {});
      if (handle) await handle.dispose().catch(() => {});
    }
    return evidence;
  }
}
