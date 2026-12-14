const url="./later.js"; let loadedModule, pendingModule;
function deferred(){ return pendingModule ??= import(url).then(m=>loadedModule=m.start({get v0(){return patching}, set v0(v){patching=v},get v1(){return replacements}, set v1(v){replacements=v},get v2(){return refCache}, set v2(v){refCache=v},get v3(){return swapped}, set v3(v){swapped=v},get v4(){return drawnFor}, set v4(v){drawnFor=v},get v5(){return typedFields}, set v5(v){typedFields=v},get v6(){return typedRefs}, set v6(v){typedRefs=v},get v7(){return swappedWhole}, set v7(v){swappedWhole=v},get v8(){return shown}, set v8(v){shown=v},get v9(){return shownAt}, set v9(v){shownAt=v},get v10(){return drawingPresses}, set v10(v){drawingPresses=v},get v11(){return pageTurn}, set v11(v){pageTurn=v},get v12(){return frame}, set v12(v){frame=v},get v13(){return refVersion}, set v13(v){refVersion=v}},trustedHTML,queryAll,attrOf,styleOf,modulesOf,idOf,hasAttr,parentElementOf,holds,elementOwn,localNameOf,serve,childNodesOf,markCurrent,sweep,PART_AGAIN,matchesOf,childrenOf,inPage,fromHere,readLater,queryOne,anchorOf,named,served,drawn,markupOf,stateOf,markTyped,focusOn,formCall,deferWholeRead,reload,notePart,partSent,textOf,navigation,typedIn,scrolledIn,sideways,readAgainLater,closestOf,tagsIn,outerOf,frameOf,comparable,drew,refName,attributesOf,scan,refChanges,nodeNameOf,scrollOf,NAV,liveStatus)); }
function apply(...args){return loadedModule ? loadedModule.apply(...args) : deferred().then(m=>m.apply(...args))}
function swapPage(...args){return loadedModule ? loadedModule.swapPage(...args) : deferred().then(m=>m.swapPage(...args))}
function swapDocument(...args){return loadedModule ? loadedModule.swapDocument(...args) : deferred().then(m=>m.swapDocument(...args))}
export function subscribe(url,handlers,{signal}={}){if(signal?.aborted)return; const base=baseURIOf(document); handlers.status?.("syncing"); if(signal?.aborted)return; const begin=m=>m.subscribe(url,handlers,signal,base); if(loadedModule)begin(loadedModule);else deferred().then(begin);}
import { parseOn } from "./on.js";
import { getter } from "./dom.js";
const trusted = (() => {
  try {
    return /** @type {{ trustedTypes?: TrustedTypes }} */ (globalThis).trustedTypes?.createPolicy("corten", {
      createHTML: (text) => text,
      createScriptURL: (url) => url,
    });
  } catch (error) {
    // A script that ran first made a policy of this name: the runtime runs, and draws nothing
    // from a string, which the browser refuses at each sink.
    console.error('corten: a script made the Trusted Types policy "corten" before the runtime', error);
  }
})();
const fromHere = (url) => url !== "" && new URL(url).origin === location.origin;
const PART = "./part.js";
const readParts = () => import(PART).then((/** @type {typeof import("./part.js")} */ part) => part.start(apply, busyBy));
const trustedHTML = (text, own = true) => {
  if (/data-corten-read-now/i.test(/** @type {string} */ (text))) readParts();
  return /** @type {string} */ (/** @type {unknown} */ (trusted && own ? trusted.createHTML(/** @type {string} */ (text)) : text));
};
const scriptsMeta = document.querySelector('meta[name="corten-scripts"]');
const scriptsDir = scriptsMeta?.getAttribute("content") ?? "/assets/scripts/";
const metas = scriptsMeta?.parentElement ?? document;
const FORMAT = "corten-format";
const FIELD = "corten-field";
const UPLOAD = "corten-upload";
const PROGRESS = "corten:progress";
const modules = new Map();
const loading = new Map();
const failed = new Map();
const untilRetry = (name) => Math.max(0, (failed.get(name)?.[1] ?? 0) - performance.now());
const arriving = new Map();
let contentLoaded = false;
document.addEventListener("DOMContentLoaded", () => {
  contentLoaded = true;
  // A module script that failed or never arrived: imported the usual way instead.
  for (const done of arriving.values()) done();
  arriving.clear();
});
const moduleScript = (name) => /** @type {HTMLScriptElement | null} */ (document.querySelector(`script[type="module"][src="${scriptsDir}${name}.js"]`));
document.addEventListener("corten:module", (event) => {
  const { name, url, exports } = /** @type {CustomEvent<{ name: string, url: string, exports: Record<string, unknown> }>} */ (event).detail;
  if (contentLoaded || modules.has(name) || moduleScript(name)?.src !== url) return;
  modules.set(name, exports);
  arriving.get(name)?.();
  arriving.delete(name);
});
function load(name) {
  let pending = loading.get(name);
  if (!pending) {
    if (untilRetry(name) > 0) return Promise.resolve();
    const url = `${scriptsDir}${name}.js`;
    const fromUrl = () =>
      import(url).then(
        (module) => {
          modules.set(name, module);
          failed.delete(name);
        },
        (error) => {
          loading.delete(name);
          const wait = Math.min(30_000, (failed.get(name)?.[0] ?? 250) * 2);
          failed.set(name, [wait, performance.now() + wait]);
          // Corten's own modules (`corten-format`) are served with any app's scripts: no component to list.
          console.error(`corten: script module ${url} did not load (is its component in App::components?)`, error);
        },
      );
    if (modules.has(name)) pending = Promise.resolve();
    else if (!contentLoaded && moduleScript(name)) {
      pending = new Promise((done) => arriving.set(name, () => done(undefined))).then(() => (modules.has(name) ? undefined : fromUrl()));
    } else pending = fromUrl();
    loading.set(name, pending);
  }
  return pending;
}
const elementOwn = Element.prototype;
const parentElementOf = getter(Node.prototype, "parentElement");
const childNodesOf = getter(Node.prototype, "childNodes");
const nodeNameOf = getter(Node.prototype, "nodeName");
const baseURIOf = getter(Node.prototype, "baseURI");
const textOf = getter(Node.prototype, "textContent");
const localNameOf = getter(elementOwn, "localName");
const namespaceOf = getter(elementOwn, "namespaceURI");
const outerOf = getter(elementOwn, "outerHTML");
const attrOf = (el, name) => elementOwn.getAttribute.call(el, name);
const hasAttr = (el, name) => elementOwn.hasAttribute.call(el, name);
const closestOf = (el, selector) => elementOwn.closest.call(el, selector);
const matchesOf = (el, selector) => elementOwn.matches.call(el, selector);
const queryOne = (root, selector) => (root instanceof Element ? elementOwn.querySelector.call(root, selector) : root.querySelector(selector));
const tagsIn = (el, tag) => elementOwn.getElementsByTagName.call(el, tag);
const holds = (el, other) => Node.prototype.contains.call(el, other);
const inPage = (el) => {
  const on = /** @type {unknown} */ (el.isConnected);
  return typeof on === "boolean" ? on : Reflect.get(Node.prototype, "isConnected", el);
};
const childrenOf = (el) => (el instanceof Element ? Reflect.get(elementOwn, "children", el) : el.children);
const attributesOf = (el) => Reflect.get(elementOwn, "attributes", el);
const styleOf = (el) => (el instanceof HTMLElement ? Reflect.get(HTMLElement.prototype, "style", el) : el.style);
const scrollOf = (el, side) => Reflect.get(elementOwn, side, el);
const queryAll = (root, selector) => (root instanceof Element ? elementOwn.querySelectorAll.call(root, selector) : root.querySelectorAll(selector));
const parsed = new WeakMap();
function bindings(el) {
  const source = attrOf(el, "data-on") ?? "";
  let entry = parsed.get(el);
  if (!entry || entry.source !== source) {
    entry = { source, list: parseOn(source) };
    for (const b of entry.list) {
      /** @type {string[]} */
      const extra = [];
      if (b.args.some(takes("f"))) extra.push(FORMAT);
      if (b.args.some(takes("~"))) extra.push(FIELD);
      if (extra.length) needs.set(b, [b.module, ...extra]);
      if (b.type === PROGRESS) load(UPLOAD);
    }
    parsed.set(el, entry);
  }
  return entry.list;
}
const needs = new WeakMap();
const needed = (b) => needs.get(b) ?? [b.module];
const isLoaded = (name) => modules.has(name);
const takes = (kind) => (arg) => arg.kind === kind || (arg.kind === "{" && arg.fields.some(([, part]) => takes(kind)(part)));
function loadFor(b) {
  const names = needs.get(b);
  return names ? Promise.all(names.map(load)) : load(b.module);
}
function scopeOf(from, owner) {
  const scope = closestOf(from, owner ? `[data-scope="${owner}"]` : "[data-scope]");
  if (!scope) throw new Error(`corten: no component root ${owner ? `data-scope="${owner}"` : "[data-scope]"} around`, { cause: from });
  return scope;
}
function findRefs(from, owner, name) {
  const scope = scopeOf(from, owner);
  // Resolved refs are kept per component root until the page's elements change: a click on a
  // row of a 500-row grid then costs a lookup, not a query of every row. During a patch, read
  // the current tree directly: draining records would wire or abort unfinished markup.
  /** @type {ReturnType<typeof refCache.get>} */
  let cached;
  let changes = 0;
  if (patching) patching = 2;
  else {
    const pending = observer.takeRecords();
    if (pending.length) observed(pending);
    cached = refCache.get(scope);
    if (!cached) refCache.set(scope, (cached = new Map()));
    // Still right while no element with this ref name joined the page and none it found left.
    changes = refChanges.get(name) ?? 0;
    const hit = cached.get(name);
    if (hit && hit.changes === changes && hit.found.every(inPage)) return hit.found.slice();
  }
  const own = attrOf(scope, "data-scope");
  const qualified = `${own}/${name}`;
  /** @type {Element[]} */
  const found = [];
  const check = (/** @type {Element} */ el) => {
    const ref = attrOf(el, "data-ref");
    if (ref === name ? closestOf(el, "[data-scope]") === scope : ref === qualified && closestOf(el, `[data-scope="${own}"]`) === scope) found.push(el);
  };
  check(scope);
  for (const el of Array.from(queryAll(scope, `[data-ref="${name}"],[data-ref="${qualified}"]`))) check(el);
  cached?.set(name, { changes, found });
  return found.slice();
}
const refChanges = new Map();
let refVersion = 0;
let refCache = new WeakMap();
function refName(el, names) {
  const ref = attrOf(el, "data-ref");
  if (ref !== null) names.add(ref.slice(ref.indexOf("/") + 1));
}
const states = new WeakMap();
let running = null;
export function keep(init) {
  if (!running) throw new Error("corten: keep() outside a handler");
  const root = scopeOf(running[0], running[1].home);
  if (states.has(root)) return /** @type {T} */ (states.get(root));
  const made = init();
  states.set(root, made);
  return made;
}
const lives = new Map();
function signalOf(el) {
  let life = lives.get(el);
  if (!life) {
    life = new AbortController();
    lives.set(el, life);
  }
  return life.signal;
}
let replacements;
export function patchRoots() {
  const roots = replacements ??= new Map();
  return [(el) => {
    for (; el; el = parentElementOf(el)) {
      const root = roots.get(el);
      if (root !== undefined) return root;
    }
  }, (el) => served.get(el)];
}
const SKIP = Symbol("skip");
function closestRef(el, owner, name, event) {
  const scope = scopeOf(el, owner);
  const own = attrOf(scope, "data-scope");
  const qualified = `${own}/${name}`;
  for (const node of event.composedPath()) {
    if (!(node instanceof Element)) continue;
    const ref = attrOf(node, "data-ref");
    if (ref === name ? closestOf(node, "[data-scope]") === scope : ref === qualified && closestOf(node, `[data-scope="${own}"]`) === scope) return node;
    if (node === scope) break;
  }
  return null;
}
function message(parts) {
  // `parts` alternates text and names and starts and ends with text, so each read is in range.
  return (args) => {
    let text = /** @type {string} */ (parts[0]);
    for (let i = 1; i < parts.length; i += 2) text += String(args[/** @type {string} */ (parts[i])]) + parts[i + 1];
    return text;
  };
}
function resolve(arg, el, event, binding) {
  switch (arg.kind) {
    case "v":
      return arg.value;
    case "%":
      return message(arg.parts);
    case "f":
      return /** @type {{ formatter: (spec: import("./format.js").Spec) => unknown }} */ (modules.get(FORMAT)).formatter(arg.spec);
    case "$e":
      return event;
    case "$t":
      return el;
    case "$s":
      return signalOf(el);
    case "$c":
      return scopeOf(el, arg.owner);
    case "*":
      return findRefs(el, arg.owner, arg.name);
    case "#":
      return new Map(findRefs(el, arg.owner, arg.name).map((found) => [attrOf(found, "data-key"), found]));
    case "=":
      // `ref={row.with(cents)}`: the value as the server wrote it, JSON, so a number is one.
      return new Map(findRefs(el, arg.owner, arg.name).map((found) => [found, JSON.parse(attrOf(found, "data-ref-value") ?? "null")]));
    case "^":
      return closestRef(el, arg.owner, arg.name, event) ?? SKIP;
    case "~":
      return /** @type {typeof import("./field.js")} */ (modules.get(FIELD)).given(el, arg, binding);
    case "{": {
      /** @type {Record<string, unknown>} */
      const group = {};
      for (const [key, part] of arg.fields) {
        const value = resolve(part, el, event, binding);
        if (value === SKIP) return SKIP;
        group[key] = value;
      }
      return group;
    }
    default: {
      const [first] = findRefs(el, arg.owner, arg.name);
      if (!first) throw new Error(`corten: ${binding.module}.${binding.name} takes ref ${arg.name}, and its component has no element with it`);
      return first;
    }
  }
}
function connectWhenLoaded(el, binding, event, ready, signal) {
  loadFor(binding).then(() => {
    if (signal.aborted || !inPage(el)) return;
    if (ready()) return void run(el, binding, event);
    const wait = Math.max(...needed(binding).map(untilRetry));
    setTimeout(() => connectWhenLoaded(el, binding, event, ready, signal), wait);
  });
}
function run(el, binding, event) {
  const module = modules.get(binding.module);
  const extra = needs.get(binding);
  if (!module || (extra && !extra.every(isLoaded))) {
    const ready = () => needed(binding).every(isLoaded);
    // Another event gets the browser's default; a module that did not load is asked for again, so
    // the next one finds it.
    if (event.type === "connect") connectWhenLoaded(el, binding, event, ready, signalOf(el));
    else loadFor(binding);
    return;
  }
  const handler = module[binding.name];
  if (typeof handler !== "function") {
    console.error(`corten: ${binding.module}.js exports no function ${binding.name}`, el);
    return;
  }
  const outer = running;
  try {
    const args = [];
    for (const arg of binding.args) {
      const value = resolve(arg, el, event, binding);
      if (value === SKIP) return;
      args.push(value);
    }
    running = [el, binding];
    const result = handler(...args);
    if (result instanceof Promise) result.catch(reportError);
  } catch (error) {
    reportError(error);
  } finally {
    running = outer;
  }
}
const listening = new Set();
const onPage = new Set();
const PAGE = "document.";
function listen(type) {
  if (type === "connect" || listening.has(type)) return;
  listening.add(type);
  const anywhere = PAGE + type;
  document.addEventListener(type, (event) => {
    if (!event.bubbles) return;
    for (const node of event.composedPath()) {
      if (!(node instanceof Element)) continue;
      if (hasAttr(node, "data-on")) for (const b of bindings(node)) if (b.type === type) run(node, b, event);
      // A handler that stops a submit's propagation keeps it from the page's outer handlers, not
      // from the runtime: a data-patch form is still sent as a patch.
      if (event.cancelBubble) return type === "submit" && patchSubmit(event);
    }
    // Each element's page-wide handlers are a listener of their own on the document: stopping the
    // event does not keep it from another's, and an element that joins during the event waits
    // for the next one. A submit one of them stopped is still sent as a patch.
    if (!onPage.size) return;
    for (const el of [...onPage]) {
      if (!inPage(el)) continue;
      for (const b of bindings(el)) if (b.type === anywhere) run(el, b, event);
    }
    if (event.cancelBubble && type === "submit") patchSubmit(event);
  });
  document.addEventListener(
    type,
    (event) => {
      const target = event.composedPath()[0];
      if (event.bubbles || !(target instanceof Element) || !hasAttr(target, "data-on")) return;
      for (const b of bindings(target)) if (b.type === type) run(target, b, event);
    },
    { capture: true },
  );
}
const connected = new Set();
function scan(root, names, inside = false) {
  for (const template of /** @type {HTMLTemplateElement[]} */ (Array.from(tagsIn(root, "template")))) modulesOf(template.content);
  const marked = Array.from(queryAll(root, "[data-on]"));
  if (!inside) {
    if (hasAttr(root, "data-on")) marked.unshift(root);
    if (names) refName(root, names);
  }
  // Rows cloned from one template carry the same refs, so a name is added once per run of them.
  if (names && !(inside && fewRefNames(root, names))) {
    // Indexed, as it was: this runs for every element a change adds (rows a view makes too).
    const refs = queryAll(root, "[data-ref]");
    let last = null;
    for (let i = 0; i < refs.length; i += 1) {
      const ref = attrOf(/** @type {Element} */ (refs[i]), "data-ref");
      if (ref !== last && ref !== null) names.add(ref.slice(ref.indexOf("/") + 1));
      last = ref;
    }
  }
  for (const el of marked) {
    let connects = false;
    for (const b of bindings(el)) {
      loadFor(b);
      if (b.type === "connect") connects = true;
      else if (b.type.startsWith(PAGE)) {
        onPage.add(el);
        listen(b.type.slice(PAGE.length));
      } else listen(b.type);
    }
    if (connects && !connected.has(el)) {
      connected.add(el);
      const event = new Event("connect");
      for (const b of bindings(el)) if (b.type === "connect") run(el, b, event);
    }
  }
}
function fewRefNames(root, names) {
  let selector = "[data-ref]";
  for (let seen = 0; seen < FEW_NAMES; seen += 1) {
    const el = queryOne(root, selector);
    if (!el) return true;
    const ref = /** @type {string} */ (attrOf(el, "data-ref"));
    names.add(ref.slice(ref.indexOf("/") + 1));
    selector += `:not([data-ref="${CSS.escape(ref)}"])`;
  }
  return false;
}
const FEW_NAMES = 8;
function sweep() {
  // Read isConnected here: sharing the read with dispatch, scan and patches slowed the sweep.
  for (const group of [lives, connected, onPage]) for (const el of group.keys()) {
    const on = /** @type {unknown} */ (el.isConnected);
    if (on === true || (on !== false && inPage(el))) continue;
    const life = group === lives ? lives.get(el) : undefined;
    group.delete(el);
    life?.abort();
  }
}
const MANY = 16;
let patching = 0;
function observed(records) {
  let removed = false;
  /** The names of the refs of the elements that joined. @type {Set<string>} */
  const names = new Set();
  /** Parents that got many children at once: scanned whole, with one query each. @type {Set<Element>} */
  const wide = new Set();
  for (const record of records) {
    if (record.removedNodes.length) removed = true;
    const added = record.addedNodes;
    const parent = record.target;
    if (added.length > MANY && parent instanceof Element && added.length * 2 >= childrenOf(parent).length) wide.add(parent);
    else for (const node of added) if (node instanceof Element && inPage(node)) scan(node, names);
  }
  // Wiring is the same however often it runs, so a parent scanned whole may hold rows wired before.
  for (const parent of wide) if (inPage(parent)) scan(parent, names, true);
  for (const name of names) refChanges.set(name, ++refVersion);
  if (removed) sweep();
  if (replacements?.size) for (const { removedNodes } of records) for (const node of removedNodes) replacements.delete(node);
}
const observer = new MutationObserver(observed);
observer.observe(document.documentElement, { childList: true, subtree: true });
function modulesOf(node) {
  /** @type {Promise<unknown>[]} */
  const pending = [];
  if (node instanceof Element && hasAttr(node, "data-on")) for (const b of bindings(node)) pending.push(loadFor(b));
  for (const el of Array.from(queryAll(node, "[data-on]"))) for (const b of bindings(el)) pending.push(loadFor(b));
  for (const template of /** @type {HTMLTemplateElement[]} */ (Array.from(queryAll(node, "template")))) pending.push(modulesOf(template.content));
  return Promise.all(pending);
}
export function patch(html, signal) {
  // Not through the runtime's policy: under Trusted Types a script's string is refused here as
  // at any other sink, so markup still comes only from the server.
  return apply(html, signal, null, undefined, false);
}
const PART_AGAIN = "template[data-corten-read-again][data-from]";
function stateOf(f, initial) {
  if (f instanceof HTMLSelectElement) {
    const marks = Array.from(f.options, (o) => +(initial ? o.defaultSelected : o.selected));
    if (initial && !f.multiple) {
      // What the browser selects from the markup: the last option marked selected, else the
      // first enabled one (none in a list box).
      const last = marks.lastIndexOf(1);
      const i = last >= 0 ? last : f.size > 1 ? -1 : Array.from(f.options).findIndex((o) => !o.disabled);
      marks.fill(0);
      if (i >= 0) marks[i] = 1;
    }
    return marks.join("");
  }
  if (f instanceof HTMLTextAreaElement) return initial ? f.defaultValue : f.value;
  if (!(f instanceof HTMLInputElement) || /^(hidden|submit|button|reset|image)$/.test(f.type)) return;
  if (/^(checkbox|radio)$/.test(f.type)) return String(initial ? f.defaultChecked : f.checked);
  if (f.type === "file" && !initial) return Array.from(f.files ?? [], (file) => `${file.name}\0${file.size}\0${file.lastModified}`).join("\0");
  return initial ? f.defaultValue : f.value;
}
const idOf = (el) => attrOf(el, "id");
const formProperty = (form, name) => Reflect.get(HTMLFormElement.prototype, name, form);
const formCall = (form, name, ...args) => /** @type {(...args: Parameters<HTMLFormElement[K]>) => unknown} */ (formProperty(form, name)).call(form, ...args);
const focusOn = (el, scroll = false) => {
  const how = { preventScroll: !scroll };
  if (el instanceof HTMLFormElement) formCall(el, "focus", how);
  else /** @type {HTMLElement} */ (el).focus(how);
};
function uuid() {
  // The version (4) in byte 6 and the variant (10xx) in byte 8.
  const b = crypto.getRandomValues(new Uint8Array(16));
  const hex = Array.from(b, (x, i) => (i === 6 ? (x & 0x0f) | 0x40 : i === 8 ? (x & 0x3f) | 0x80 : x).toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}
function renewSubmitKeys(form) {
  for (const field of Array.from(formProperty(form, "elements"))) {
    if (field instanceof HTMLInputElement && field.hasAttribute("data-submit")) {
      field.value = uuid();
    }
  }
}
function fillSubmitKeys(form) {
  for (const field of Array.from(formProperty(form, "elements"))) {
    if (field instanceof HTMLInputElement && !field.value && field.hasAttribute("data-submit")) field.value = uuid();
  }
}
function sentState(form) {
  /** @type {Map<Element, string | undefined>} */
  const sent = new Map();
  for (const f of Array.from(formProperty(form, "elements"))) sent.set(f, stateOf(f));
  return sent;
}
const served = new WeakMap();
function serve(root) {
  // A query a tag each: the browser finds one tag faster than a list of them, and a load runs it
  // over the whole page.
  for (const el of [root, ...Array.from(queryAll(root, "details")), ...Array.from(queryAll(root, "dialog"))]) {
    if (el instanceof HTMLDetailsElement || el instanceof HTMLDialogElement) served.set(el, el.open);
  }
}
const NAV = "a[href][data-nav]";
const ARIA_CURRENT = "aria-current";
const PAGE_MARK = ' aria-current="page"';
const HTML_NS = "http://www.w3.org/1999/xhtml";
function serializedIn(node, root) {
  while (node !== root) {
    node = /** @type {Element} */ (parentElementOf(node));
    if (/^(template|area|base|basefont|bgsound|br|col|embed|frame|hr|img|input|keygen|link|meta|param|source|track|wbr)$/i.test(localNameOf(node))) return false;
  }
  return true;
}
const navNamespace = (ns) => ns === HTML_NS || ns === "http://www.w3.org/2000/svg";
const currentOf = (link) => elementOwn.getAttributeNS.call(link, null, ARIA_CURRENT);
const managedNav = (node) => matchesOf(node, NAV) && navNamespace(namespaceOf(node));
const markedNodes = (el) => [el, ...elementOwn.querySelectorAll.call(el, "[aria-current]")];
const markupOf = (el) => comparable(withoutNavMark(el));
let comparisonDocument;
function withoutNavMark(el) {
  const html = outerOf(el);
  if (html.indexOf(PAGE_MARK) < 0 || !html.includes(' data-nav="')) return html;
  const pieces = html.split(PAGE_MARK);
  // For one occurrence, try just one element. A value selector alone does not prove
  // the namespace of the attribute, so check it even on that path.
  const nodes = pieces.length === 2 ? [elementOwn.querySelector.call(el, '[aria-current="page"]') ?? el] : markedNodes(el);
  // Each visible, unnamespaced page mark contributes one occurrence, in preorder.
  // Only when that accounts for all of them do we know which substrings to keep.
  let i = 0;
  for (const node of nodes) {
    if (currentOf(node) !== "page") continue;
    if (++i >= pieces.length || !serializedIn(node, el)) return withoutAmbiguousNavMark(el);
    if (!managedNav(node)) pieces[i] = PAGE_MARK + pieces[i];
  }
  return i === pieces.length - 1 ? pieces.join("") : withoutAmbiguousNavMark(el);
}
function withoutAmbiguousNavMark(el) {
  // A form named "implementation" can shadow the live document's getter.
  const copy = (comparisonDocument ??= Reflect.get(Document.prototype, "implementation", document).createHTMLDocument()).importNode(el, true);
  for (const node of markedNodes(copy)) if (managedNav(node) && currentOf(node) === "page") elementOwn.removeAttributeNS.call(node, null, ARIA_CURRENT);
  return outerOf(copy);
}
const comparable = (html) => {
  if (/<noscript/i.test(html)) html = html.replace(/<noscript\b([^>]*)>[\s\S]*?<\/noscript>/gi, "<noscript$1></noscript>");
  if (html.includes(' nonce="')) html = html.replace(/ nonce="[^"]*"/g, "");
  return html;
};
const drawn = new WeakMap();
const partSent = new WeakMap();
const partIds = new Set();
const notePart = (part) => {
  const id = idOf(part);
  if (id) partIds.add(id);
};
for (let el = document.querySelector("main"); el && el !== document.body; el = parentElementOf(el)) {
  // Take the server's markup before ranking changes it; the other comparisons are deferred to a write.
  const parent = parentElementOf(el);
  for (const beside of parent ? Array.from(childrenOf(parent)) : []) if (beside !== el) drawn.set(beside, withoutNavMark(beside));
}
for (const part of Array.from(document.querySelectorAll("[data-corten-page]"))) partSent.set(part, markupOf(part)), notePart(part);
function frameOf(doc) {
  const parts = [];
  // Each element by its distance from <main>, so two <div>s around it are two entries.
  let depth = 0;
  for (let el = doc.querySelector("main"); el; el = parentElementOf(el), depth++) {
    parts.push(`${depth}<${localNameOf(el)}`);
    for (const a of Array.from(attributesOf(el))) if (a.name !== "nonce" && a.name !== "aria-busy") parts.push(`${depth} ${a.name}="${a.value}"`);
  }
  for (const el of Array.from(doc.head.children)) {
    // The page's values (`style={..}`) are its own, set on what is swapped in (`setVars`).
    if (localNameOf(el) === "style" && textOf(el)?.startsWith("[data-vars=")) continue;
    if (!matchesOf(el, 'title, script, [data-corten-head], link[data-corten-style], link[rel="modulepreload"]')) parts.push(markupOf(el));
  }
  return parts;
}
let frame = { parts: new Set(frameOf(document)), sent: null };
const NOTICE = "corten-notice";
const noticeOf = (res) => (res.headers.has(NOTICE) ? new URLSearchParams(res.headers.get(NOTICE) ?? "") : null);
function announce(notice) {
  if (notice && !notice.has("d")) document.dispatchEvent(new CustomEvent("corten:notice", { bubbles: true, detail: { message: notice.get("m") ?? "" } }));
}
const scrolledIn = new Set();
const sideways = new Set();
document.addEventListener(
  "scroll",
  (event) => {
    const el = event.target;
    if (!(el instanceof Element)) return;
    scrolledIn.add(el);
    if (scrollOf(el, "scrollLeft")) sideways.add(el);
  },
  { capture: true, passive: true },
);
function markCurrent(kept = []) {
  const here = location.pathname;
  /** Each link, group (itself when ungrouped), rank, and entry order. @type {[Element, Element | string, number, string | null][]} */
  const links = [];
  /** Winning rank and order per group; null order means a tie is resolved by depth alone. @type {Map<Element | string, [number, string | null]>} */
  const winners = new Map();
  /** The comparison key of `here`, made for the first group with other addresses. @type {string | undefined} */
  let page;
  for (const link of Array.from(document.querySelectorAll(NAV))) {
    // An anchor adopted from another document can keep its original realm's prototype.
    const ns = namespaceOf(link);
    if (!navNamespace(ns)) continue;
    const html = ns === HTML_NS;
    const named = link.getAttribute("data-nav-group");
    const group = named ?? link;
    let rank = -1;
    const href = /** @type {string} */ (link.getAttribute("href"));
    const path = isPath(href) ? (html ? /** @type {HTMLAnchorElement} */ (link).pathname : svgNavPath(link, href)) : "";
    if (path) {
      const section = link.getAttribute("data-nav") === "section";
      if (named?.endsWith("+")) rank = alsoRank(link, path, (page ??= keyOf(here)), section);
      else rank = 2 * navDepth(here, path, section) + 1;
    }
    const order = rank < 0 || named === null ? null : link.getAttribute("data-nav-order");
    links.push([link, group, rank, order]);
    if (rank < 0) continue;
    const best = winners.get(group);
    const depth = navRankDepth(rank);
    const bestDepth = best ? navRankDepth(best[0]) : -1;
    if (!best || depth > bestDepth) {
      winners.set(group, [rank, order]);
    } else if (depth === bestDepth && best[1] !== null &&
      // The server writes unsigned entry numbers as ASCII-ordered digits, shortest first.
      (order === null || rank > best[0] || (rank === best[0] && (order.length < best[1].length || (order.length === best[1].length && order < best[1]))))) {
      winners.set(group, [rank, order]);
    }
  }
  /** Each link to bring into view, and the rows to leave as they are for it. @type {[Element, Element[]][]} */
  const made = [];
  for (const [link, group, rank, order] of links) {
    const best = winners.get(group);
    const current = currentOf(link);
    if (rank >= 0 && best && (best[1] === null ? navRankDepth(rank) === navRankDepth(best[0]) : rank === best[0] && order === best[1])) {
      if (current !== "page") {
        elementOwn.setAttributeNS.call(link, null, ARIA_CURRENT, "page");
        made.push([link, []]);
      } else if (!seenNav.has(link)) made.push([link, kept]);
    } else if (current !== null) elementOwn.removeAttributeNS.call(link, null, ARIA_CURRENT);
    seenNav.add(link);
  }
  // In the next frame, once the page is laid out.
  if (made.length) requestAnimationFrame(() => made.forEach(([link, leave]) => inView(link, leave)));
}
const navRankDepth = (rank) => Math.floor(rank / 2);
function svgNavPath(link, href) {
  try {
    const url = new URL(href, link.baseURI);
    const origin = location.origin;
    if (origin !== "null" && url.origin === origin) return url.pathname;
  } catch {
    // A path cannot be resolved against an unusable base (for example, `mailto:`).
  }
}
function alsoRank(link, path, page, section) {
  let rank = 2 * navDepth(page, keyOf(path), section) + 1;
  for (const at of link.getAttribute("data-nav-also")?.split(" ") ?? []) {
    rank = Math.max(rank, 2 * navDepth(page, at, section));
  }
  return rank;
}
function navDepth(page, path, section) {
  const base = path.replace(/\/+$/, "");
  return page === path || (section && page.startsWith(`${base}/`)) ? base.length : -1;
}
function keyOf(path) {
  return path.replaceAll("|", "%7C").replace(/%[\da-f]{2}/gi, (escape) => escape.toUpperCase());
}
const isPath = (href) => /^\/(?![/\\\t\n\r])/.test(href);
const seenNav = new WeakSet();
const scrollWidthOf = getter(Element.prototype, "scrollWidth");
const clientWidthOf = getter(Element.prototype, "clientWidth");
const clientLeftOf = getter(Element.prototype, "clientLeft");
function inView(el, leave) {
  if (!el.getClientRects().length) return;
  for (let box = parentElementOf(el); box && box !== document.body; box = parentElementOf(box)) {
    if (scrollWidthOf(box) <= clientWidthOf(box) || !/auto|scroll/.test(getComputedStyle(box).overflowX)) continue;
    if (leave.includes(box)) return;
    const [b, e] = [elementOwn.getBoundingClientRect.call(box), el.getBoundingClientRect()];
    if (e.left >= b.left && e.right <= b.right) return;
    // A link wider than the box: its start at the start of the box's content, inside its border
    // and padding.
    const style = getComputedStyle(box);
    const left =
      e.width < b.width
        ? (e.left + e.right - b.left - b.right) / 2
        : style.direction === "rtl"
          ? e.right - (b.right - parseFloat(style.borderRightWidth) - parseFloat(style.paddingRight))
          : e.left - (b.left + clientLeftOf(box) + parseFloat(style.paddingLeft));
    /** @type {(options: ScrollToOptions) => void} */ (elementOwn.scrollBy).call(box, { left, behavior: "instant" });
    return;
  }
}
const shellKey = queryOne(metas, 'meta[name="corten-shell"]')?.getAttribute("content") ?? null;
function shellChanged(res) {
  const key = res.headers.get("corten-shell");
  return key !== null && shellKey !== null && key !== shellKey;
}
function focusInvalid(form) {
  const id = formProperty(form, "id");
  const home = (inPage(form) ? form : id && document.getElementById(id)) || document.querySelector("main");
  const active = document.activeElement;
  if (active && active !== document.body && (!home || !holds(home, active))) return;
  const field = (home && queryOne(home, '[aria-invalid="true"]')) ?? document.querySelector('main [aria-invalid="true"]');
  if (field instanceof HTMLElement) focusOn(field, true);
}
const prefetched = new Map();
const PREFETCH_FRESH_MS = 10_000;
const PREFETCH_MAX = 8;
function discard(entry) {
  entry?.stop.abort();
}
function pageKey(url) {
  const key = new URL(url);
  key.hash = "";
  return key.href;
}
function prefetch(target) {
  // Without the Navigation API a click is a full page load, which cannot use a prefetched swap.
  if (!("navigation" in window)) return;
  const link = target instanceof Element ? closestOf(target, "a[href]") : null;
  if (!(link instanceof HTMLAnchorElement) || link.target || link.hasAttribute("download")) return;
  if (link.closest("[data-reload], [data-no-prefetch]")) return;
  const url = new URL(link.href, location.href);
  // The page a visit is fetching is not prefetched as well: the address stays this page's until
  // it is in, and a hover then (the pointer back on its link, on a part of it, on another link to
  // it) would fetch it a second time.
  if (url.origin !== location.origin || pageKey(url) === pageKey(new URL(location.href)) || pageKey(url) === fetching?.key) return;
  const key = pageKey(url);
  // The user asked the browser to save data.
  if (/** @type {Navigator & { connection?: { saveData?: boolean } }} */ (navigator).connection?.saveData) return;
  const now = performance.now();
  const hit = prefetched.get(key);
  if (hit && now - hit.at < PREFETCH_FRESH_MS) return;
  prefetched.delete(key);
  discard(hit);
  for (const [old, entry] of prefetched) {
    if (prefetched.size < PREFETCH_MAX && now - entry.at < PREFETCH_FRESH_MS) break;
    prefetched.delete(old);
    discard(entry);
  }
  const stop = new AbortController();
  // `Purpose: prefetch` says no one asked for the page yet (a script may not send `Sec-Purpose`),
  // so a debug build can name a page too costly to fetch on a hover.
  // An answer that is neither a page nor Corten's redirect (a proxy's 204 or 503 to a prefetch) is
  // not handed to the click, which fetches the page again rather than load the document in full;
  // its body is not read, so the request is aborted. The entry stays until it is stale, so a
  // hover does not ask a refusing proxy again sooner.
  const response = fetch(key, { headers: { corten: "nav", purpose: "prefetch" }, priority: "low", signal: stop.signal }).then(
    (res) => (res.headers.has("corten-page") || res.headers.has("corten-location") ? res : Promise.reject(res)),
  );
  response.catch(() => stop.abort());
  prefetched.set(key, { at: now, response, stop });
}
let fetching = null;
const reading = new Set();
const afterReads = [];
let hoverTimer;
document.addEventListener("pointerover", (event) => {
  clearTimeout(hoverTimer);
  // A short dwell, so moving the pointer across a list does not fetch every link.
  hoverTimer = setTimeout(() => prefetch(event.target), 65);
});
document.addEventListener("pointerout", () => clearTimeout(hoverTimer));
document.addEventListener("touchstart", (event) => prefetch(event.target), { passive: true });
async function visit(url, signal, redirected, again, place, source, whole, through = writesIn, precommit) {
  const key = pageKey(url);
  // A read again fetches the page on screen, which no prefetch takes.
  const going = again ? null : { key };
  const hit = again || whole ? undefined : prefetched.get(key);
  prefetched.delete(key);
  const fresh = hit && performance.now() - hit.at < PREFETCH_FRESH_MS;
  // A redirected visit has its answer already, so a prefetch of the same page goes unused.
  // A visit left before its prefetched answer is used stops that request too.
  const stopPrefetch = fresh && !redirected ? () => discard(hit) : undefined;
  if (stopPrefetch && !signal.aborted) signal.addEventListener("abort", stopPrefetch, { once: true });
  else discard(hit);
  signal.throwIfAborted();
  // Marked busy as this visit's (past a form control named setAttribute): a newer visit's mark
  // is not cleared when this one ends. A form's navigation marks the form and the button that
  // sent it, one outside it (`form=`) too.
  const mine = {};
  const form = source instanceof HTMLButtonElement || source instanceof HTMLInputElement ? source.form : null;
  const busy = again ? [] : [document.querySelector("main"), form ?? source, form && source];
  for (const el of busy) if (el) busyBy.set(el, mine), formCall(el, "setAttribute", "aria-busy", "true");
  // Cleared when the visit ends, or at once when it is abandoned.
  const idle = () => {
    for (const el of busy) if (el && busyBy.get(el) === mine) formCall(el, "removeAttribute", "aria-busy");
  };
  signal.addEventListener("abort", idle);
  if (going) fetching = going;
  // Counted until it ends or is abandoned, whichever comes first: an abandoned visit draws nothing
  // (it checks its signal before each draw), and what it still awaits (a section stylesheet, a
  // prefetched answer) may never end. Then what waits runs, after the navigation's own end (its
  // focus reset, its scroll), in a task.
  const read = { whole: !!whole };
  if (!again) reading.add(read);
  const done = () => {
    if (reading.delete(read) && !reading.size) for (const run of afterReads.splice(0)) setTimeout(run);
  };
  signal.addEventListener("abort", done);
  // One abandoned before it started gets no abort event.
  if (signal.aborted) done();
  try {
    /** @type {Response} */
    let res;
    try {
      res = redirected
        ? redirected
        : hit && fresh
          ? await hit.response.catch(() => fetch(url, { headers: { corten: "nav" }, signal }))
          : // After a write, the whole document, as a full load reads it. A read again sends back
            // the notice the page drew, which it draws the same.
            await fetch(url, { headers: readHeaders(!!whole, again), signal });
    } catch (error) {
      if (signal.aborted) throw error;
      if (deferWholeRead(whole && again)) return;
      // Offline or the server is unreachable: load the URL as a normal navigation, which the
      // service worker (if any) answers with the offline page, and the browser otherwise explains.
      await precommit?.commit();
      signal.throwIfAborted();
      reload();
      return;
    }
    signal.throwIfAborted();
    // Sent to a place on a page (`route.at(id)`) or another site: the server names it here, since
    // `fetch` follows a redirect but drops its `#id`, and cannot read another origin's answer.
    // Where the address waits for the answer, this navigation has not changed it yet: the next one
    // takes its place in history (a link's new entry) and this one ends unseen, so the link's
    // address never shows. Elsewhere the link's address is already in, and is replaced.
    // Read against the answer's URL, as a full load's redirect is, whatever the address is now.
    const to = res.headers.get("corten-location");
    if (to) {
      go(new URL(to, res.url).href, { history: precommit?.history ?? "replace", info: { [LOAD]: true, [KEEP_PLACE]: place, [SOURCE]: source, [WRITTEN]: whole } });
      return;
    }
    // The address changes now that the answer is here, as a full load's does: whatever is done
    // with the answer after this (a swap, a full load) starts from it.
    const took = (await precommit?.commit(res)) ?? false;
    // The address it draws the page for: the redirect's target when the address took it.
    const drew = pageKey(took ? new URL(res.url) : url);
    signal.throwIfAborted();
    if (deferWholeRead(whole && again)) return;
    const notice = noticeOf(res);
    // A read again's notice is the one the page drew and the user has seen: a full load in its
    // place does not say it again. The answer does not say whether the notice was sent back or is
    // another tab's cookie notice for this path; that one is then not announced here either.
    if (again) notice?.set("r", "");
    if (!res.headers.has(whole ? "corten-shell" : "corten-page") || shellChanged(res)) {
      reload(notice);
      return;
    }
    // The server redirected (a `Caller` sending someone to sign in). Changing the address with
    // history.replaceState would abort this navigation and the body with it, so read the body,
    // then navigate again to where it came from, in place of this entry, with the page in hand.
    if (res.redirected && !redirected && !took) {
      const page = new Response(await res.text(), { headers: res.headers });
      askedAfter.set(page, through);
      signal.throwIfAborted();
      go(res.url, { history: "replace", info: { [REDIRECTED]: page, [KEEP_PLACE]: place, [SOURCE]: source, [WRITTEN]: whole } });
      return;
    }
    const html = await res.text();
    signal.throwIfAborted();
    if (deferWholeRead(whole && again)) return;
    // Read again with nothing new (the write has not landed yet): the page stays as it is, with
    // what the user typed and its live streams.
    if (again && !whole && html === swapped) {
      readAgainLater();
      return;
    }
    // A page loaded in full instead announces the notice once it has loaded. A read again's is the
    // one the page drew already.
    const stay = again || place !== undefined;
    const swappedIn = whole
      ? await swapDocument(html, signal, notice, !!again, stay, false, { through }, drew)
      : await swapPage(html, signal, stay, notice, null, undefined, undefined, drew);
    if (swappedIn && !again) announce(notice);
  } finally {
    if (stopPrefetch) signal.removeEventListener("abort", stopPrefetch);
    signal.removeEventListener("abort", idle);
    idle();
    if (fetching === going) fetching = null;
    signal.removeEventListener("abort", done);
    done();
  }
}
function readHeaders(whole, again) {
  /** @type {Record<string, string>} */
  const headers = { corten: whole ? "page" : "nav" };
  if (again && shown !== null) headers[NOTICE] = new URLSearchParams({ p: location.pathname, m: shown }).toString();
  return headers;
}
const busyBy = new WeakMap();
let swapped = "";
let shown = null;
let swappedWhole = "";
let readAgainPage = 0;
const READ_AGAIN = Symbol("corten.readAgain");
function readAgainLater() {
  const page = ++readAgainPage;
  const tag = document.head.querySelector("noscript[data-corten-read-again]");
  const seconds = Number(tag?.getAttribute("data-corten-read-again"));
  if (!(seconds > 0) || document.querySelector(`main ${PART_AGAIN}`)) return;
  // A script's `replaceState` keeps the entry's key, a navigation to another entry does not.
  const entry = navigation?.currentEntry?.key;
  const path = location.pathname;
  readLater(
    seconds,
    () => page === readAgainPage && (navigation ? navigation.currentEntry?.key === entry : location.pathname === path),
    () => {
      if (!navigation) return reload();
      // A read cancelled on its way (a script's `replaceState`, as a sort in place does) is read
      // again later while this is still the entry: only a swapped page starts the next. A read
      // that failed stops them, as before.
      go(location.href, { history: "replace", info: { [READ_AGAIN]: true } }).catch((/** @type {unknown} */ error) => {
        const cancelled = error instanceof DOMException && error.name === "AbortError";
        if (cancelled && page === readAgainPage && navigation.currentEntry?.key === entry) readAgainLater();
      });
    },
  );
}
function readLater(seconds, wanted, read) {
  const wait = () => {
    if (!wanted()) return;
    if (document.hidden) document.addEventListener("visibilitychange", wait, { once: true });
    else if (submits.size || navigation?.transition) setTimeout(wait, seconds * 1000);
    else read();
  };
  setTimeout(wait, seconds * 1000);
}
const navigation = /** @type {Navigation | undefined} */ (window.navigation);
const REDIRECTED = Symbol("corten.redirected");
const KEEP_PLACE = Symbol("corten.keepPlace");
const LOAD = Symbol("corten.load");
const SOURCE = Symbol("corten.source");
const WRITTEN = Symbol("corten.written");
let writesIn = 0;
const undrawn = new Set();
const failedInView = new Set();
function failedUndrawn() {
  for (const n of undrawn) if (failedInView.has(n)) return true;
  return false;
}
function deferWholeRead(wholePoll) {
  if (!wholePoll || !failedUndrawn()) return false;
  readAgainLater();
  return true;
}
function failedWrite(n = ++writesIn) {
  failedInView.add(n);
  undrawn.add(n);
  return n;
}
function drew({ through, write }) {
  for (const n of undrawn) if (n <= through || n === write) undrawn.delete(n);
  for (let n = through + 1; n <= writesIn; n++) if (n !== write) undrawn.add(n);
}
const askedAfter = new WeakMap();
let loaded = document.readyState === "complete";
if (!loaded) addEventListener("load", () => (loaded = true), { once: true });
function sendsAs(form, submitter) {
  const button = submitter instanceof HTMLButtonElement || submitter instanceof HTMLInputElement ? submitter : null;
  return {
    method: button?.hasAttribute("formmethod") ? button.formMethod : formProperty(form, "method"),
    action: button?.hasAttribute("formaction") ? button.formAction : formProperty(form, "action"),
    enctype: button?.hasAttribute("formenctype") ? button.formEnctype : formProperty(form, "enctype"),
  };
}
function startedBy(event) {
  const el = event.info?.[SOURCE] ?? event.sourceElement;
  return el instanceof Element ? el : null;
}
function posts(event) {
  const button = event.sourceElement;
  if (!(button instanceof HTMLButtonElement || button instanceof HTMLInputElement) || !(button.form instanceof HTMLFormElement)) return !!event.formData;
  return sendsAs(button.form, button).method === "post";
}
const sourceIn = (event, selector) => event.sourceElement instanceof Element && !!closestOf(event.sourceElement, selector);
function fragmentOf(fragment) {
  const find = (/** @type {string} */ name) =>
    name ? (document.getElementById(name) ?? Array.from(document.getElementsByName(name)).find((el) => localNameOf(el) === "a")) : undefined;
  // One character per byte: each escape's, and each ASCII character's own.
  const bytes = fragment.replace(/%([\da-f]{2})/gi, (_, hex) => String.fromCharCode(parseInt(hex, 16)));
  return find(fragment) ?? find(new TextDecoder(undefined, { ignoreBOM: true }).decode(Uint8Array.from(bytes, (c) => c.charCodeAt(0))));
}
navigation?.addEventListener("navigate", (/** @type {RuntimeNavigateEvent} */ event) => {
  // A script's history.pushState or replaceState (a tab that puts itself in the address) is the
  // page's own: nothing to fetch. Back and forward between pages this runtime swapped are
  // same-document traversals too, and do need the page.
  const skip =
    !event.canIntercept ||
    !loaded ||
    // A navigation the server sent, or the page reading itself again, is fetched even when only
    // the `#id` differs from the address, or nothing does.
    (!event.info?.[LOAD] && !event.info?.[READ_AGAIN] && (event.hashChange || (event.destination.sameDocument && event.navigationType !== "traverse"))) ||
    event.downloadRequest !== null ||
    posts(event) ||
    event.navigationType === "reload" ||
    sourceIn(event, "[data-reload]");
  if (skip) return;
  const url = new URL(event.destination.url);
  const again = event.info?.[READ_AGAIN];
  // The dwell of the link followed ends: the server may answer with another page (a redirect),
  // which a prefetch of the link would fetch again. A read again leaves a dwell over another link.
  if (!again) clearTimeout(hoverTimer);
  const redirected = event.info?.[REDIRECTED];
  // A write this navigation cuts off before its answer came: the server may have applied it, so
  // the page is read whole, as after a write whose page is not drawn yet. It is numbered after
  // `through`: the server may still be running it as this page is read, so it stays undrawn once
  // the page is drawn, for the next navigation to read whole again. One whose answer came is in the
  // record already (a patch not in yet is undrawn), numbered before the page is asked for.
  // The writes answered before the page is asked for, which its layout draws.
  const through = redirected ? (askedAfter.get(redirected) ?? 0) : writesIn;
  let cut = false;
  if (!again && submits.size) {
    for (const pending of submits.values()) {
      if (!pending.write || pending.answered) continue;
      cut = true;
      if (pending.went) undrawn.add(++writesIn);
    }
    // Replies would patch the wrong page. Record every cut-off before aborting any of them.
    for (const pending of submits.values()) pending.controller.abort();
  }
  // A whole draw can replace the layout's failure UI. Leave it to another page, even if another
  // write is undrawn or the last whole page asked to be read again while its write lands.
  const written = !!event.info?.[WRITTEN] ||
    ((undrawn.size > 0 || cut || (!!again && swappedWhole !== "")) &&
      !((again || pageKey(url) === pageKey(new URL(location.href))) && failedUndrawn()));
  // The same page read again, or a form or link marked `data-keep-place` (filters applied as they
  // change): the page changes under the user, who stays where they were reading, on the control
  // they used. Kept across a redirect the server answers with.
  const place = again || sourceIn(event, "[data-keep-place]") ? placeOf(document.activeElement) : event.info?.[KEEP_PLACE];
  if (place === undefined) {
    // Back and forward: the browser puts the user back where they were on that entry.
    if (event.navigationType === "traverse") {
      event.intercept({ handler: () => visit(url, event.signal, redirected, false, undefined, undefined, written, through) });
      return;
    }
    // A new page starts at its `#id`, else at the top, by the browser's own scroll to the fragment
    // (`scroll()`), as a full load does: it makes the element `:target`, finds an `<a name>` too,
    // moves focus to it when it can take focus, and reads the address the navigation committed (a
    // redirect's). Focus is then the Navigation API's to reset, as for any navigation. Called here
    // once the page is swapped in (`scroll: "manual"`), so what it did can be checked after it:
    // Firefox's may neither scroll there nor set `:target` (as after a document's first fragment
    // scroll, a full load's included), may scroll to the top instead, or keeps an element the swap
    // left in place (outside `<main>`) as the target without scrolling to it again, so a changed
    // position does not show where it went. Only a focus in it or a `:target` it set does; else the
    // element is scrolled to here. A `focus` event, heard on the window before the element's own
    // handlers (which may blur it again, so that no `focusin` follows), or another focused element
    // after it, shows a focus whatever the page did next. Then the page's own code ran in it, and
    // what it did stands: a scroll or a focus of its own, or a change to the address, which ends
    // this navigation (its fragment is read before). `scroll()` may throw (a handler of the page's
    // called it first), and the listener goes either way.
    const after = () => {
      if (event.signal.aborted) return;
      const fragment = location.hash.slice(1);
      const [was, focused] = [document.querySelector(":target"), document.activeElement];
      let moved = false;
      const move = () => (moved = true);
      addEventListener("focus", move, true);
      try {
        event.scroll();
      } finally {
        removeEventListener("focus", move, true);
      }
      if (event.signal.aborted || !fragment || moved || focused !== document.activeElement) return;
      const at = fragmentOf(fragment);
      if (at && (at === was || document.querySelector(":target") !== at)) elementOwn.scrollIntoView.call(at);
    };
    interceptVisit(event, (precommit) => visit(url, event.signal, redirected, false, undefined, startedBy(event), written, through, precommit), after, { scroll: "manual" });
    return;
  }
  const after = () => {
    // Back to the control, unless the user has moved on meanwhile.
    const now = document.activeElement;
    const el = place && (!now || now === document.body) ? placeAt(place) : undefined;
    if (!el || !place) return;
    focusOn(el);
    // One that cannot take focus (disabled, hidden, inert) did not: no other control is tried.
    if (document.activeElement !== el) return;
    try {
      const [start, end, direction] = place.caret;
      if (start !== null && (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) el.setSelectionRange(start, end, direction);
    } catch {}
  };
  const visiting = (/** @type {Precommit | undefined} */ precommit) => visit(url, event.signal, redirected, again, place, startedBy(event), written, through, precommit);
  // A page reading itself again keeps its address: nothing to wait for.
  interceptVisit(event, visiting, after, { scroll: "manual", focusReset: "manual" }, !again);
});
function go(url, options) {
  // Called only where the browser has the Navigation API.
  // navigate() returns both promises; lib.dom models the Web IDL dictionary's fields as optional.
  const { committed, finished } = /** @type {Required<NavigationResult>} */ (/** @type {NonNullable<typeof navigation>} */ (navigation).navigate(url, options));
  committed.catch(() => {});
  return finished;
}
const PRECOMMIT = "NavigationPrecommitController" in window;
function interceptVisit(event, run, after, options, early = true) {
  if (!early || !PRECOMMIT || !event.cancelable || event.navigationType === "traverse") {
    event.intercept({ ...options, handler: () => run(undefined).then(after) });
    return;
  }
  /** @type {() => void} */
  let committed = () => {};
  // The commit's handler runs once the address is the page's; an abandoned navigation never gets
  // there, so its abort lets the visit stop waiting.
  const ready = new Promise((resolve) => {
    committed = () => {
      event.signal.removeEventListener("abort", committed);
      resolve(undefined);
    };
  });
  /** @type {Promise<void>} */
  let visiting = Promise.resolve();
  event.intercept({
    ...options,
    precommitHandler: (controller) =>
      new Promise((answered, failed) => {
        const commit = async (/** @type {Response | undefined} */ res) => {
          let took = false;
          if (res?.redirected) {
            // `fetch` drops the `#id`; a full load's redirect keeps the link's when it names none.
            const to = new URL(res.url);
            to.hash ||= new URL(event.destination.url).hash;
            try {
              controller.redirect(to.href);
              took = true;
            } catch {
              // Not one the address can take (another origin): navigated to again, as before.
            }
          }
          answered(undefined);
          await ready;
          return took;
        };
        try {
          visiting = run({ commit, history: event.navigationType === "replace" ? "replace" : "push" });
        } catch (error) {
          committed();
          throw error;
        }
        // A visit that ends before its answer (a full load) lets the navigation end too. One left
        // for another (back, or a second link) ends quietly: the browser does not handle a
        // precommit handler's failure once its navigation is aborted, and would log it.
        visiting.then(answered, (error) => {
          committed();
          return event.signal.aborted ? answered(undefined) : failed(error);
        });
      }),
    handler: () => {
      committed();
      return visiting.then(after);
    },
  });
  if (event.signal.aborted) committed();
  else event.signal.addEventListener("abort", committed, { once: true });
}
const typedIn = new Map();
let drawnFor = navigation?.currentEntry?.key ?? "";
let shownAt = pageKey(new URL(location.href));
let pageTurn = { n: 0 };
let drawingPresses = null;
navigation?.addEventListener("currententrychange", () => {
  if (!navigation?.transition) (drawnFor = navigation?.currentEntry?.key ?? drawnFor), (shownAt = pageKey(new URL(location.href)));
});
let typedFields;
let typedRefs;
function markTyped(field) {
  if (!navigation) return;
  if (!typedFields) {
    typedFields = new WeakSet();
    if (typeof WeakRef === "function") typedRefs = [];
  }
  if (typedRefs) {
    if (typedFields.has(field)) return;
    if (typedRefs.length < 64) typedRefs.push(new WeakRef(field));
    else typedRefs = undefined;
  }
  typedFields.add(field);
}
if (navigation) for (const type of ["input", "change"])
  document.addEventListener(type, (event) => event.target instanceof Element && markTyped(event.target), { capture: true, passive: true });
function placeOf(el) {
  const name = el && attrOf(el, "name");
  const id = el && idOf(el);
  const root = el && closestOf(el, "main");
  const anchor = !id && name && root && el && idOf(anchorOf(root, el));
  const control = name && el ? `${named(el, name)}:not([type=hidden i])` : "";
  const main = !id && control ? `main ${control}` : "";
  const at = id ? `#${CSS.escape(id)}` : anchor ? `#${CSS.escape(anchor)} ${control}` : main;
  if (!at) return null;
  const f = el;
  /** @type {[number | null, number | null, "forward" | "backward" | "none" | undefined]} */
  let caret = [null, null, undefined];
  try {
    if (f instanceof HTMLInputElement || f instanceof HTMLTextAreaElement) caret = [f.selectionStart, f.selectionEnd, f.selectionDirection ?? undefined];
  } catch {}
  const nth = (/** @type {string} */ selector) => Array.prototype.indexOf.call(document.querySelectorAll(selector), el);
  return { at, nth: nth(at), main, mainNth: main ? nth(main) : -1, caret };
}
function placeAt(place) {
  const at = document.querySelectorAll(place.at);
  return at.length || !place.main ? at[place.nth] : document.querySelectorAll(place.main)[place.mainNth];
}
function anchorOf(root, el) {
  let anchor = el;
  while (anchor !== root) {
    anchor = /** @type {Element} */ (parentElementOf(anchor));
    if (idOf(anchor)) break;
  }
  return anchor;
}
function named(el, name) {
  const value = attrOf(el, "value");
  const choice = /^(checkbox|radio)$/.test(attrOf(el, "type") ?? "") ? (value === null ? ":not([value])" : `[value="${CSS.escape(value)}"]`) : "";
  return `${localNameOf(el)}[name="${CSS.escape(name)}"]${choice}`;
}
let left = 0;
function reload(notice = null) {
  left += 1;
  if (notice && !notice.has("r")) {
    try {
      sessionStorage.setItem(NOTICE, JSON.stringify([location.pathname, notice.get("m"), Date.now() + 60000]));
    } catch {
      // No session storage (a sandboxed frame): the page loads without it.
    }
  }
  location.reload();
}
addEventListener("pagehide", () => (left += 1));
const submits = new Map();
const sentFrom = new WeakSet();
const DRAWS_WHOLE = "corten-draws=whole";
const sentEntries = (data) => {
  const crlf = (/** @type {string} */ text) => text.replace(/\r\n?|\n/g, "\r\n");
  return Array.from(data, ([name, value]) => [crlf(name), crlf(typeof value === "string" ? value : value.name)]);
};
addEventListener("submit", patchSubmit);
addEventListener("submit", (event) => event.target instanceof HTMLFormElement && fillSubmitKeys(event.target), true);
function patchSubmit(event) {
  const form = event.target;
  if (event.defaultPrevented || !(form instanceof HTMLFormElement) || !hasAttr(form, "data-patch")) return;
  const submitter = /** @type {SubmitEvent} */ (event).submitter;
  const sends = sendsAs(form, submitter);
  // A dialog's form closes the dialog and sends nothing: the browser's to do.
  if (sends.method === "dialog") return;
  event.preventDefault();
  send(form, submitter, sends);
}
function asking(form, submitter) {
  const focused = document.activeElement;
  const el = submitter ?? (focused && Array.from(formProperty(form, "elements")).includes(focused) ? focused : form);
  const ids = new Set();
  for (let at = closestOf(el, "dialog, details"); at;) {
    const id = attrOf(at, "id");
    if (id) ids.add(id);
    const parent = parentElementOf(at);
    at = parent && closestOf(parent, "dialog, details");
  }
  return ids;
}
async function send(form, submitter, sends, within = asking(form, submitter)) {
  sentFrom.add(form);
  const turn = drawingPresses ? { n: pageTurn.n } : pageTurn;
  drawingPresses?.push([form, turn]);
  const data = new FormData(form, submitter);
  const method = sends.method.toUpperCase();
  const url = new URL(sends.action);
  const entries = sentEntries(data);
  const fields = new URLSearchParams(entries);
  // A file by its size and time too: another file of the same name is a new submit.
  const key = `${method} ${url.href} ${fields} ${Array.from(data.values(), (v) => (typeof v === "string" ? "" : `${v.size}/${v.lastModified}`))}`;
  const previous = submits.get(form);
  if (previous?.write) {
    // Sent once the write's answer is in; the same values as the write's again send nothing. A
    // button that waits is busy with the write's marks, one it replaced no longer.
    const waiting = previous.next;
    previous.next = previous.key === key ? undefined : (submitter ?? null);
    previous.nextWithin = within;
    // A form in the layout can be pressed after a visit, while an earlier write is still out.
    previous.nextTurn = turn;
    if (waiting && waiting !== previous.next && waiting !== previous.by && busyBy.get(waiting) === previous.mine) formCall(waiting, "removeAttribute", "aria-busy");
    if (previous.next) previous.busy.push(previous.next), busyBy.set(previous.next, previous.mine), formCall(previous.next, "setAttribute", "aria-busy", "true");
    return;
  }
  if (previous?.key === key) return;
  const sent = sentState(form);
  const controller = new AbortController();
  const { signal } = controller;
  // The form and the control that sent it (a button outside it, by `form=`, too) are busy until
  // the answer is drawn, as this submit's: a newer submit's marks are not cleared when this one
  // ends.
  const mine = {};
  const busy = submitter ? [form, submitter] : [form];
  // Cleared at once when it is abandoned (a newer submit of the form, a navigation), not when its
  // own code next runs, after its fetch rejects or once what it waits on to draw has loaded (#1108).
  signal.addEventListener("abort", () => {
    for (const el of busy) if (busyBy.get(el) === mine) formCall(el, "removeAttribute", "aria-busy");
  });
  const pending = { key, controller, write: method !== "GET", went: false, answered: false, n: 0, next: /** @type {HTMLElement | null | undefined} */ (undefined), nextWithin: /** @type {Set<string> | undefined} */ (undefined), mine, busy, by: submitter };
  const leftAt = left;
  submits.set(form, pending);
  /** @type {RequestInit} */
  // This runtime draws a write's own page whole, which a server sends only to one that says so, as
  // an HTTP preference (RFC 7240): a runtime from before gets `<main>`, and a server from before
  // ignores a preference it does not know.
  const init = { method, headers: { corten: "action", prefer: DRAWS_WHOLE }, signal };
  if (method === "GET") url.search = fields.toString();
  else if (sends.enctype === "multipart/form-data") init.body = data;
  else {
    // The browser's content types, which name no charset (fetch adds one to a URLSearchParams).
    const plain = sends.enctype === "text/plain";
    init.body = plain ? entries.map(([name, value]) => `${name}=${value}\r\n`).join("") : fields.toString();
    init.headers = { corten: "action", prefer: DRAWS_WHOLE, "content-type": plain ? "text/plain" : "application/x-www-form-urlencoded" };
  }
  for (const el of busy) busyBy.set(el, mine), formCall(el, "setAttribute", "aria-busy", "true");
  // The submit this one replaces ends once this one holds the marks they share, so the form and a
  // button sending again are not cleared and marked again.
  previous?.controller.abort();
  // A write can change any page, so nothing fetched before it is reused, nor anything prefetched
  // while it was on its way (which may predate it, or use up a notice it sets).
  const forget = () => {
    if (method === "GET") return;
    for (const entry of prefetched.values()) discard(entry);
    prefetched.clear();
  };
  forget();
  // The writes answered before this one is sent, which its own page, if it answers with one, draws.
  const through = writesIn;
  try {
    // A multipart write whose form has an `on:corten:progress` handler goes by XMLHttpRequest, which
    // reports how much of the body is sent; fetch does not. Any other submit is a fetch.
    const progress =
      init.body instanceof FormData && url.origin === location.origin && hasAttr(form, "data-on") && bindings(form).some((b) => b.type === PROGRESS);
    const upload = progress && (await load(UPLOAD), /** @type {typeof import("./upload.js") | undefined} */ (modules.get(UPLOAD)))?.upload;
    // Left while the module loaded (a navigation; a newer submit of a write waits for this one):
    // nothing is sent.
    signal.throwIfAborted();
    // Out: one a navigation cuts off from here, or that fails on its way, may be applied all the same.
    pending.went = true;
    const res = upload
      ? await upload(
          url,
          method,
          /** @type {FormData} */ (init.body),
          signal,
          ({ loaded, total, lengthComputable }) => {
            if (!signal.aborted) formCall(form, "dispatchEvent", new ProgressEvent(PROGRESS, { loaded, total, lengthComputable }));
          },
          /** @type {Record<string, string>} */ (init.headers),
        )
      : await fetch(url, init);
    forget();
    // A whole answer below 500 is definitive: the write applied or was refused, and the form gets
    // a new key. A 5xx (a 502 from a proxy can hide a committed write), a network error, an abort
    // or a body cut off on the way keeps the key, so a retry is the same submission.
    // Only the submit still in flight for the form renews its key: a newer one of the same form
    // (which aborted this one) went with this key, and its answer is still to come.
    const renew = () => res.status < 500 && submits.get(form)?.controller === controller && renewSubmitKeys(form);
    const location_ = res.headers.get("corten-location");
    if (location_) {
      renew();
      submits.delete(form);
      if (navigation) {
        if (method !== "GET") undrawn.add(++writesIn);
        // The page it sends the browser to keeps the marks until it is drawn.
        go(location_, { info: { [LOAD]: true, [WRITTEN]: method !== "GET", [SOURCE]: submitter ?? form } });
      } else {
        // Without the Navigation API, a URL that differs only in its `#id` would only scroll.
        const to = new URL(location_, location.href);
        const same = pageKey(to) === pageKey(new URL(location.href));
        location.assign(to);
        if (same) reload();
      }
    } else if (fromHere(res.url) && res.headers.has("corten-shell") && shellChanged(res)) {
      renew();
      reload(noticeOf(res));
    } else if (fromHere(res.url) && (res.headers.has("corten-patch") || res.headers.has("corten-shell"))) {
      // A write's own page, whole: the write is done, and what it changed around `<main>` is drawn
      // only once the page is in. Until then (its modules loading, or a navigation that leaves it),
      // every navigation reads the whole page, as after a write that redirects. A `<main>`
      // answer with a matching shell key leaves that to the next navigation.
      const patch = res.headers.has("corten-patch");
      const whole = !patch && !res.headers.has("corten-page");
      // Its page whole, or one that took it (a patch, `<main>`), is numbered as it comes, undrawn
      // until it is in: a patch that drew a layout element may be drawn over by an older page's
      // layout, which then puts it back as undrawn ({@link drew}).
      const write = method !== "GET" && (whole || res.ok) ? ++writesIn : 0;
      if (write) undrawn.add(write);
      // A 5xx says the write failed (a toast), but a proxy's 502 can hide one that was applied.
      // In the record now, or with nothing to record (a refusal): a navigation from here on does
      // not count it as cut off, and a page asked for from now on is made after it.
      pending.n = write || (method !== "GET" && res.status >= 500 ? failedWrite() : 0);
      pending.answered = true;
      const body = await res.text();
      renew();
      signal.throwIfAborted();
      if (res.headers.has("corten-patch")) {
        await apply(body, signal, sent, res.ok, undefined, undefined, within);
        // In: what it drew is current until a page made before it is drawn over it.
        if (!signal.aborted) undrawn.delete(write);
      } else {
        const notice = noticeOf(res);
        // A page: a `GET` form's is `<main>` alone (`corten-page`), as a navigation's is. A write's
        // own page is whole, as the page a write redirects to is, so what the write changed around
        // `<main>` (a count the layout reads) is drawn as a browser without JavaScript draws it.
        if (res.headers.has("corten-page")) {
          await swapPage(body, signal, false, notice);
          announce(notice);
        } else if (await swapDocument(body, signal, notice, false, false, true, { through, write })) announce(notice);
      }
      signal.throwIfAborted();
      if (!write && pending.n) failedWrite(pending.n);
      if (res.status === 422) focusInvalid(form);
      // Sent after an answer that took the write (2xx) or refused only its input (422). Not after a
      // refusal of the state it was made against (a 409 or 410, "someone saved first"): the user
      // reads it first, or the waiting submit would overwrite what they have not seen. Nor after a
      // 5xx, which may hide a write that was applied or not, under the same key.
      if (!res.ok && res.status !== 422) pending.next = undefined;
    } else {
      // A 5xx it does not draw failed where the page says so (`corten:error`), applied or not.
      if (method !== "GET" && res.status >= 500) pending.n = failedWrite();
      // Nothing to draw: a navigation from here on does not count it as cut off.
      pending.answered = true;
      // An answer the runtime does not draw is whole once its body has arrived too.
      await res.arrayBuffer();
      signal.throwIfAborted();
      if (res.status === 204 || res.status === 205) {
        // Done, with nothing to draw (RFC 9110, 15.3.5): the page stays and a waiting submit goes.
        // A 205 also asks for the form as it came (15.3.6), unless the user changed a field since
        // it was sent (a control added since counts, and so does text a number or date input
        // cannot read, whose value is "") or pressed again with other values: their work is kept,
        // as against a patch.
        const unchanged = (/** @type {Element} */ f) => sent.has(f) && stateOf(f) === sent.get(f) && !(/** @type {HTMLInputElement} */ (f).validity?.badInput);
        if (res.status === 205 && pending.next === undefined && Array.from(formProperty(form, "elements")).every(unchanged)) formCall(form, "reset");
        renew();
      } else {
        renew();
        // The page did not change, so the waiting submit would meet the same answer (a 409 for its
        // version): the page says so with `corten:error`, and the user sends it again.
        if (pending.n) failedWrite(pending.n);
        pending.next = undefined;
        sayFailed(form, { status: res.status }, turn);
      }
    }
  } catch (error) {
    // A write a navigation cut off was numbered by that navigation. One that failed on its way where
    // the page says so (the network failed, or the body of an answer that took it was cut off, or
    // did not draw) may have been applied too: the next navigation reads the whole page, but not the
    // page reading itself again, which would draw away the failure shown.
    if (signal.aborted) return;
    if (pending.n) failedWrite(pending.n);
    else if (pending.went && !pending.answered && method !== "GET") failedWrite();
    // Offline, the server unreachable, or the browser leaving the page (a full navigation without
    // the Navigation API cancels it): the form stays as it is, and the page can say so. A submit
    // that waited goes with it, since it would fail the same way, and the user sends it again.
    pending.next = undefined;
    sayFailed(form, { status: 0, error }, turn);
  } finally {
    // Cleared when this submit ends, but not those a newer submit of the form or the page a
    // redirect sends the browser to marked again (theirs, cleared when they end).
    const current = submits.get(form);
    for (const el of busy) if (busyBy.get(el) === mine) formCall(el, "removeAttribute", "aria-busy");
    if (current?.controller === controller) {
      submits.delete(form);
      // After the answer is drawn, in a task of its own. A visit can draw another page before
      // this task runs, even though the write is no longer pending for the visit to abort.
      const { next, nextWithin } = current;
      if (next !== undefined && !signal.aborted) {
        const { nextTurn } = current;
        setTimeout(() => left === leftAt && nextTurn?.n === pageTurn.n && sendAgain(form, next, nextWithin));
      }
    }
  }
}
function inPlaceOf(form) {
  const id = idOf(form);
  return formProperty(form, "isConnected") ? form : id ? document.getElementById(id) : null;
}
function sayFailed(form, detail, turn) {
  // A navigation draws `<main>` and the layout's elements that are the page's, and the whole
  // layout only after a write: a form in the page outside them it leaves where it is.
  let kept = formProperty(form, "isConnected") && !Array.from(reading).some((read) => read.whole);
  for (let up = /** @type {Element | null} */ (form); kept && up; up = parentElementOf(up))
    kept = localNameOf(up) !== "main" && !hasAttr(up, "data-corten-page") && !partIds.has(idOf(up) ?? "");
  if (reading.size && !kept) {
    afterReads.push(() => sayFailed(form, detail, turn));
    return;
  }
  const at = inPlaceOf(form);
  const event = new CustomEvent("corten:error", { bubbles: true, cancelable: true, detail });
  const successor =
    at instanceof HTMLFormElement &&
    turn.n === pageTurn.n &&
    hasAttr(at, "data-patch") &&
    !sentFrom.has(at) &&
    /** @type {const} */ (["action", "method"]).every((name) => formProperty(at, name) === formProperty(form, name));
  if (at === form || successor) formCall(/** @type {HTMLFormElement} */ (at), "dispatchEvent", event);
  else document.dispatchEvent(event);
}
function sendAgain(form, submitter, within) {
  const now = inPlaceOf(form);
  if (!(now instanceof HTMLFormElement) || !hasAttr(now, "data-patch")) return;
  const all = /** @type {HTMLElement[]} */ (Array.from(formProperty(now, "elements")));
  const by =
    !submitter || all.includes(submitter)
      ? submitter
      : all.find(
          (el) =>
            localNameOf(el) === localNameOf(submitter) &&
            ["type", "name", "value", "formaction", "formmethod", "formenctype", "formnovalidate"].every((a) => el.getAttribute(a) === submitter.getAttribute(a)),
        );
  if (by !== undefined) send(now, by, sendsAs(now, by), within);
}
function liveStatus(el, status) {
  el.setAttribute("status", status);
  el.dispatchEvent(new Event("corten-status", { bubbles: true }));
}
customElements.define(
  "corten-live",
  class extends HTMLElement {
    /** @type {EventSource | null} */
    source = null;
    /** Patches apply in the order they arrive, each after the modules it needs. */
    applied = Promise.resolve();
    connectedCallback() {
      const src = this.getAttribute("src");
      if (!src) throw new Error("corten: <corten-live> needs a src attribute");
      // `since` is the app's cursor the page was rendered at: the first connection sends it, so
      // the server only sends what changed after it. A reconnect sends the last fragment's id as
      // Last-Event-ID, which the server reads first.
      const since = this.getAttribute("since");
      const url = new URL(src, location.href);
      if (since) url.searchParams.set("since", since);
      // The connection shows on the element, for CSS and scripts: `status` is connecting, live,
      // reconnecting (the browser retries), closed (it gave up) or ended (the server finished), and
      // `stale-since` is when a live stream dropped, until it is live again. Each change of
      // `status` dispatches `corten-status`.
      // Its fields are written through `LiveFields`, not `this`: checked JavaScript takes a property a
      // method sets first as declared (docs/design.md#choice-handlers-checked-where-called).
      const turn=this.turn={}; liveStatus(this,"connecting"); const begin=m=>{if(this.turn===turn&&this.isConnected)m.connect.call(this,url)}; if(loadedModule) begin(loadedModule); else deferred().then(begin);
    }
    disconnectedCallback() {
      this.source?.close();
    }
  },
);
markCurrent();
scan(document.documentElement, null);
serve(document);
readAgainLater();
{
  const main = document.querySelector("main");
  if (main && queryOne(main, PART_AGAIN)) deferred().then(m=>m.readPartsAgain(main));
}
if (metas.querySelector("[data-corten-part]")) readParts();
export const ready = Promise.all(loading.values()).then(() => undefined);
try {
  const kept = sessionStorage.getItem(NOTICE);
  if (kept !== null) {
    sessionStorage.removeItem(NOTICE);
    // What `reload` wrote, or not: storage is the browser's, and outlives a version of the runtime.
    const [path, text, until] = /** @type {unknown[]} */ (JSON.parse(kept));
    if (path === location.pathname && typeof text === "string" && typeof until === "number" && Date.now() < until) ready.then(() => setTimeout(() => announce(new URLSearchParams({ m: text }))));
  }
} catch {
  // No session storage, or not what reload wrote: nothing to say.
}
const devStart = queryOne(metas, 'meta[name="corten-dev"]')?.getAttribute("content");
if (devStart) {
  new EventSource("/corten/dev").addEventListener("message", (event) => {
    if (/** @type {MessageEvent<string>} */ (event).data !== devStart) reload();
  });
  // A failed load is the browser's own error, which names the URL: a message of the runtime's
  // would be bytes every production page carries.
  const checks = "/corten/dev.js";
  import(checks);
}
if (queryOne(metas, 'meta[name="corten-zone"]')) {
  document.cookie = `corten-zone=${Intl.DateTimeFormat().resolvedOptions().timeZone};path=/;max-age=31536000;samesite=lax`;
}
const worker = queryOne(metas, 'meta[name="corten-sw"]')?.getAttribute("content");
if (worker && "serviceWorker" in navigator) {
  addEventListener("load", () => {
    navigator.serviceWorker.register(/** @type {string} */ (/** @type {unknown} */ (trusted ? trusted.createScriptURL(worker) : worker))).catch((error) => console.error("corten: service worker registration failed", error));
  });
}
