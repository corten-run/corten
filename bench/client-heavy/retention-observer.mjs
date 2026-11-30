// Lives in the page, before any app module. Unlike the ordinary journey observer,
// this must not keep a detached screen or element-bound handlers alive itself.
export function installRetention(app) {
  const doc = document, identity = crypto.randomUUID();
  const native = { add: EventTarget.prototype.addEventListener, remove: EventTarget.prototype.removeEventListener,
    raf: window.requestAnimationFrame.bind(window), timeout: window.setTimeout.bind(window) };
  const registrations = new Set(), delegates = new Set(), timers = new Set(), tasks = new Map();
  const cortenDelegates = new Set(["document:DOMContentLoaded:false", "document:corten:module:false", "document:scroll:true:passive",
    "document:pointerover:false", "document:pointerout:false", "document:touchstart:false:passive", "document:change:true:passive",
    "window:pagehide:false", "window:submit:false", "window:submit:true",
    "document:click:false", "document:click:true", "document:input:false", "document:input:true", "document:input:true:passive"]);
  const ids = new WeakMap();
  let samples = [], probeCount = 0, cycle, dispose, host, source, refused = 0, prunedAborts = 0;
  const scope = (target) => target === window.clientSource ? "source" : target === window ? "window"
    : target === doc ? "document" : target === doc.body ? "body" : target === doc.documentElement ? "html" : null;
  const dictionary = (options) => options != null && (typeof options === "object" || typeof options === "function");
  const pruneIfAborted = (r) => {
    // The signal's state, not the (synthetic or suppressible) event, determines native removal.
    if (!r.signal?.aborted) return false;
    registrations.delete(r);
    prunedAborts++;
    return true;
  };
  const pruneAborted = () => {
    for (const r of registrations) pruneIfAborted(r);
    return prunedAborts;
  };
  const registration = (target, type, callback, capture) => {
    for (const r of registrations) {
      if (r.target !== target || r.type !== type || r.callback !== callback || r.capture !== capture) continue;
      if (!pruneIfAborted(r)) return r;
    }
  };
  EventTarget.prototype.addEventListener = function(type, callback, options) {
    const owner = scope(this);
    if (!owner || !callback) return native.add.call(this, type, callback, options);
    // Read the caller's dictionary only at registration. Leave an omitted
    // passive value undefined so Chromium still applies its target/type default.
    const snapshot = dictionary(options)
      ? { capture: !!options.capture, once: !!options.once, passive: options.passive, signal: options.signal }
      : { capture: !!options };
    const { capture, once, passive, signal } = snapshot;
    if (signal?.aborted) return native.add.call(this, type, callback, snapshot);
    const existing = registration(this, type, callback, capture);
    if (existing) return native.add.call(this, type, existing.wrapped, snapshot);
    const r = { target: this, owner, type, callback, capture, passive: !!passive, signal };
    const key = `${owner}:${type}:${r.capture}${r.passive ? ":passive" : ""}`;
    const caller = new Error().stack?.split("\n")[2] ?? "";
    // Narrow, one-per-key document-lifetime framework delegates. None of these
    // exemptions apply to source listeners, or to duplicate global registrations.
    r.infrastructure = !delegates.has(key) && (
      (app === "corten" && cortenDelegates.has(key) && /\/corten\/runtime\.js:\d+:\d+\)?$/.test(caller)) ||
      (app === "react" && key === "document:selectionchange:false" && /\/react\/app\.js:\d+:\d+\)?$/.test(caller)));
    r.wrapped = function(event) {
      if (once) registrations.delete(r);
      return typeof callback === "function" ? callback.call(this, event) : callback.handleEvent(event);
    };
    native.add.call(this, type, r.wrapped, snapshot);
    if (r.infrastructure) delegates.add(key);
    registrations.add(r);
  };
  EventTarget.prototype.removeEventListener = function(type, callback, options) {
    if (!scope(this)) return native.remove.call(this, type, callback, options);
    const capture = dictionary(options) ? !!options.capture : !!options;
    const r = registration(this, type, callback, capture);
    if (!r) return native.remove.call(this, type, callback, capture);
    registrations.delete(r);
    return native.remove.call(this, type, r.wrapped, capture);
  };
  for (const [set, clear, repeat] of [["setTimeout", "clearTimeout", false], ["setInterval", "clearInterval", true],
    ["requestAnimationFrame", "cancelAnimationFrame", false], ["requestIdleCallback", "cancelIdleCallback", false]]) {
    if (!window[set]) continue;
    const start = window[set].bind(window), cancel = window[clear].bind(window);
    const pending = set.startsWith("set") ? timers : new Set();
    if (pending !== timers) tasks.set(set, pending);
    window[set] = (callback, ...args) => {
      if (typeof callback !== "function") { refused++; throw new Error("string timers are not observed"); }
      const id = start(function(...values) { if (!repeat) pending.delete(id); return callback.apply(this, values); }, ...args);
      pending.add(id);
      return id;
    };
    window[clear] = (id) => { cancel(id); pending.delete(Number(id)); };
  }
  const microtasks = new Set(), microtask = window.queueMicrotask.bind(window);
  tasks.set("microtask", microtasks);
  window.queueMicrotask = (callback) => {
    const token = {};
    microtask(() => { microtasks.delete(token); callback(); }); microtasks.add(token);
  };
  if (window.scheduler?.postTask) {
    const post = window.scheduler.postTask.bind(window.scheduler), pending = new Set();
    tasks.set("postTask", pending);
    window.scheduler.postTask = (callback, options) => {
      const work = post(callback, options); pending.add(work);
      return work.finally(() => pending.delete(work));
    };
  }
  const NativeChannel = window.MessageChannel, messages = new Set();
  tasks.set("message", messages);
  window.MessageChannel = class extends NativeChannel {
    constructor() {
      super();
      const closed = new WeakSet();
      for (const [from, to] of [[this.port1, this.port2], [this.port2, this.port1]]) {
        const pending = [], post = from.postMessage.bind(from), close = to.close.bind(to);
        from.postMessage = (...args) => {
          post(...args);
          if (closed.has(from) || closed.has(to)) return;
          const token = {}; pending.push(token); messages.add(token);
        };
        for (const event of ["message", "messageerror"]) native.add.call(to, event, () => messages.delete(pending.shift()));
        to.close = () => {
          close();
          closed.add(to);
          for (const token of pending.splice(0)) messages.delete(token);
        };
      }
    }
  };
  for (const name of ["Worker", "SharedWorker", "WebSocket", "EventSource", "RTCPeerConnection", "WebTransport"]) {
    if (window[name]) window[name] = class { constructor() { refused++; throw new Error(`${name} is outside the local lifecycle diagnostic`); } };
  }
  const resourceCounts = (beforeGc) => {
    if (window.clientSource !== source) throw new Error("the app replaced its input source");
    let subscriptions = 0;
    const listeners = [], infrastructure = [];
    for (const r of registrations) {
      if (pruneIfAborted(r)) continue;
      if (r.owner === "source") subscriptions++;
      else (r.infrastructure ? infrastructure : listeners).push(`${r.owner}:${r.type}:${r.capture ? "capture" : "bubble"}${r.passive ? ":passive" : ""}`);
    }
    // A callback dropped only after the pre-GC sweep may have kept its view alive during GC.
    if (beforeGc !== undefined && beforeGc !== prunedAborts) throw new Error("listener abort changed during heap collection");
    for (const target of [window, doc, doc.documentElement, doc.body]) {
      const names = new Set();
      for (let p = target; p; p = Object.getPrototypeOf(p)) {
        for (const name of Object.getOwnPropertyNames(p)) if (/^on[a-z]/.test(name)) names.add(name);
      }
      for (const name of names) if (typeof target[name] === "function") listeners.push(`${scope(target)}:${name}:property`);
    }
    return { subscriptions, listeners, infrastructure, timers: timers.size,
      pending: Object.fromEntries([...tasks].map(([type, items]) => [type, items.size])), refused };
  };
  const visible = (node) => node.checkVisibility({ visibilityProperty: true, opacityProperty: true });
  const settle = () => new Promise((resolve) => native.raf(() => native.raf(resolve)));
  const observe = (node, kind) => {
    if (!ids.has(node)) { ids.set(node, ++probeCount); samples.push({ kind, cycle, ref: new WeakRef(node) }); }
    return ids.get(node);
  };
  const checkConnected = (node, kind, cycle, allowedHost) => {
    if (node?.isConnected && !allowedHost?.contains(node)) {
      throw new Error(`sampled ${kind} from cycle ${cycle} remains connected outside the mount host`);
    }
  };
  const dom = () => {
    const screen = doc.getElementById("screen");
    if (!screen || !host.contains(screen) || !visible(screen)) throw new Error("no visible mounted screen");
    observe(screen, "screen");
    const text = (node) => {
      if (!node || !visible(node)) throw new Error("missing or invisible component text");
      const walker = doc.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      for (let part; (part = walker.nextNode());) {
        if (part.textContent.trim() && !visible(part.parentElement)) throw new Error("invisible component text");
      }
      return node.textContent;
    };
    const rows = [...screen.querySelectorAll("tr[data-row]")].filter((r) => !r.hidden && visible(r));
    const selected = rows.filter((r) => r.getAttribute("aria-selected") === "true" || r.hasAttribute("data-selected"));
    if (selected.length > 1) throw new Error("multiple selected rows");
    return { rows: rows.map((r) => ({ id: text(r.cells[0]), label: text(r.querySelector("[data-select]")), node: observe(r, "row") })),
      selected: selected.length ? text(selected[0].cells[0]) : null,
      cards: [...screen.querySelectorAll("[data-card]")].map((c) => ({ id: text(c.querySelector("b")), priceMinor: Number(text(c.querySelector("span"))), node: observe(c, "card") })),
      totalMinor: Number(text(screen.querySelector("#total"))), filter: screen.querySelector("#filter").value };
  };
  window.clientObserver = { visible, settle, dom, loaded: () => JSON.parse(doc.getElementById("fixture").textContent).initial, now: () => performance.now() };
  window.retention = {
    identity, resourceCounts, pruneAborted,
    bindSource() {
      if (source || !(window.clientSource instanceof EventTarget)) throw new Error("expected one native input source");
      source = window.clientSource;
    },
    async mount(index) {
      if (host || doc.getElementById("mount")) throw new Error("prior mount host still present");
      cycle = index;
      host = doc.createElement("main"); host.id = "mount"; doc.body.append(host); observe(host, "host");
      if (window.retentionMount) dispose = window.retentionMount(host);
      else { await window.clientMount(); dispose = window.clientDetach; }
      if (typeof dispose !== "function") throw new Error("missing native disposer");
      await settle();
    },
    async unmount() {
      await dispose(); dispose = undefined;
      await settle();
      for (const { ref, kind, cycle } of samples) checkConnected(ref.deref(), kind, cycle, host);
      if (host.children.length || doc.getElementById("screen")) throw new Error("native disposal did not remove its rendered elements");
      host.remove(); host = undefined;
    },
    async quiet(count, ms) {
      // Real source, independent of the app's detach path. No reset between cycles.
      if (window.clientSource !== source) throw new Error("the app replaced its input source");
      source.dispatchEvent(new CustomEvent("tick", { detail: count }));
      await new Promise((resolve) => native.timeout(resolve, ms)); await settle();
    },
    sample() {
      const retained = {};
      // A cleared WeakRef cannot become live again. Keep every survivor across cycles.
      samples = samples.filter(({ kind, cycle, ref }) => {
        const node = ref.deref();
        if (!node) return false;
        checkConnected(node, kind, cycle);
        const row = retained[cycle] ??= {};
        row[kind] = (row[kind] ?? 0) + 1;
        return true;
      });
      return { probes: probeCount, retained };
    },
  };
}
