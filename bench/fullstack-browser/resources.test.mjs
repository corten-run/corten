// Browser-primitive apparatus tests only, never native contender captures.
import test from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { performance } from "node:perf_hooks";
import { chromium } from "@playwright/test";
import { waitForInitialReactHydration } from "./journey.mjs";
import { replacementHomeURL } from "./navigation.mjs";
import { hotwireResourceObserverSource, installResourceObserver, leptosResourceObserverSource, livewireResourceObserverSource,
  nuxtResourceObserverSource, observeRetiredLivewireSubmit, ResourceAudit } from "./resources.mjs";
import { hotwireObserverSha256, hotwireResourceOwners, leptosObserverSha256, livewireObserverSha256,
  nuxtObserverSha256, PlatformLifecycle } from "./lifecycle.mjs";
import { astroClientRouterPath } from "./navigation.mjs";
import { nativeDOM, nativeForm, observeLivewireSubmit, observeNetwork } from "./observe.mjs";
import { probeRetainedLivewireSubmit, readLivewireForm, readRetiredDOM } from "./retired.mjs";
import { lacksLivewireRetirement, lacksLivewireWrite, projectForm, releasedLivewireForm } from "./capture.mjs";

test("document-start observers match their replay digests", () => {
  for (const [name, source, digest] of [
    ["Hotwire", hotwireResourceObserverSource, hotwireObserverSha256],
    ["Leptos", leptosResourceObserverSource, leptosObserverSha256],
    ["Livewire", livewireResourceObserverSource, livewireObserverSha256],
    ["Nuxt", nuxtResourceObserverSource, nuxtObserverSha256],
  ]) assert.equal(createHash("sha256").update(source).digest("hex"), digest, name);
});

test("Livewire capture distinguishes a renewed Document observer from an unrelated one", { timeout: 30000 }, async () => {
  const script = `const observer = new MutationObserver(() => {});
    const observe = () => observer.observe(document, { childList: true, subtree: true });
    observe();
    window.renew = () => { observer.disconnect(); observe(); };
    document.addEventListener("click", () => {});`;
  const other = 'new MutationObserver(() => {}).observe(document, { childList: true, subtree: true });';
  const digest = value => createHash("sha256").update(value).digest("hex");
  const browser = await chromium.launch();
  try {
    const context = await browser.newContext(), page = await context.newPage();
    await page.route("http://127.0.0.1/**", route => {
      const path = new URL(route.request().url()).pathname;
      if (path.endsWith(".js")) return route.fulfill({ contentType: "text/javascript", body: path === "/runtime.js" ? script : other });
      return route.fulfill({ contentType: "text/html", body: '<article class=marketplace></article><script src="/runtime.js"></script>' });
    });
    const cdp = await context.newCDPSession(page), lifecycle = new PlatformLifecycle(cdp);
    await lifecycle.enable(); await lifecycle.enableDomains();
    await lifecycle.observeCortenRegistrations(livewireResourceObserverSource, "livewire");
    const resources = new ResourceAudit(page, cdp, true, lifecycle);
    await page.goto("http://127.0.0.1/marketplace/en-US/item_1");
    const read = async () => {
      const sample = await resources.checkpoint();
      const receipt = await lifecycle.documentResourceReceipt(sample);
      assert.equal(receipt?.observer, sample.observer);
      return receipt;
    };
    const before = await read(), [original, listener] = before.registrations;
    assert.deepEqual(original.slice(7, 9), [digest(script), "MutationObserver"]);
    assert.deepEqual(listener.slice(7, 10), [digest(script), "click", null]);
    await page.evaluate(() => { window.renew(); history.pushState(null, "", "/"); });
    await page.addScriptTag({ url: "/other.js" });
    const after = await read(), renewed = after.registrations.find(row => row[0] === "subscriptions" && row[7] === digest(script));
    const unrelated = after.registrations.find(row => row[0] === "subscriptions" && row[7] === digest(other));
    assert.ok(renewed && unrelated);
    assert.equal(after.realm, before.realm);
    assert.notEqual(renewed[1], original[1]);
    assert.deepEqual(renewed.slice(2, 10), original.slice(2, 10));
    assert.equal(unrelated[2], original[2]);
    assert.notEqual(unrelated[9], original[9]);
    await page.evaluate(() => document.addEventListener("click", () => {}));
    assert.equal(await lifecycle.documentResourceReceipt(await resources.checkpoint()), null);
  } finally { await browser.close(); }
});

test("the Laravel hydration marker releases its listener and is not installed again in the same document", async () => {
  const layout = readFileSync(new URL("../fullstack/apps/laravel/resources/views/components/layout.blade.php", import.meta.url), "utf8");
  const script = layout.match(/<script>([^]*?)<\/script>/)?.[1];
  assert.ok(script);
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    await page.evaluate(installResourceObserver);
    const listeners = () => page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint().unattributed.listeners);
    const before = await listeners();
    await page.addScriptTag({ content: script });
    assert.equal(await listeners(), before + 1);
    const first = await page.evaluate(() => {
      document.dispatchEvent(new Event("livewire:initialized"));
      return window.__hydratedAt;
    });
    assert.ok(Number.isFinite(first) && first >= 0);
    await page.addScriptTag({ content: script });
    assert.equal(await listeners(), before);
    assert.equal(await page.evaluate(() => window.__hydratedAt), first);
  } finally { await browser.close(); }
});

test("read the same retained Livewire form before and after the runtime unregisters it", async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    await page.setContent('<article class="marketplace"><section wire:id="old" class="marketplace__alert">'
      + '<form method="post" wire:submit="save"></form></section></article>');
    const root = await page.locator("article").elementHandle();
    const form = await root.$("form");
    const observe = (expected) => root.evaluate(readLivewireForm, { form, expected });
    await root.evaluate((element) => {
      const owner = element.querySelector("section");
      globalThis.Livewire = { find: (id) => id === "old" ? { $el: owner } : undefined };
    });
    assert.deepEqual(await observe(null),
      { component: "old", connected: true, registered: true });
    await root.evaluate((element) => element.remove());
    assert.deepEqual(await observe("old"),
      { component: "old", connected: false, registered: true });
    await page.evaluate(() => { globalThis.Livewire.find = () => undefined; });
    assert.deepEqual(await observe("old"),
      { component: "old", connected: false, registered: false });
    assert.equal(await observe("other"), null);
    await root.evaluate((element) => {
      const original = element.querySelector("form");
      original.replaceWith(original.cloneNode(true));
    });
    assert.equal(await observe("old"), null, "a matching replacement cannot stand in for the original form");
    await page.evaluate(() => { delete globalThis.Livewire; });
    assert.equal(await observe("old"), null);
  } finally { await browser.close(); }
});

test("the retired probe refuses persistent and self-removing native submit handlers", async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    await page.setContent('<article class="marketplace"><h1>Original</h1><section class="marketplace__alert">'
      + '<form method="post" wire:submit="save"></form></section></article>');
    await page.evaluate(installResourceObserver);
    const { scope } = await page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint());
    const root = await page.locator("article").elementHandle(), form = await root.$("form");
    const probeSubmit = () => observeRetiredLivewireSubmit(page, () =>
      root.evaluate(probeRetainedLivewireSubmit, { form, scope }));
    await root.evaluate((root) => root.remove());
    for (const selfRemoving of [false, true]) {
      await form.evaluate((form, selfRemoving) => {
        globalThis.__retainedSubmitCalls = 0;
        form.onsubmit = () => {
          globalThis.__retainedSubmitCalls++;
          if (selfRemoving) form.onsubmit = null;
        };
      }, selfRemoving);
      assert.equal(await page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint().unattributed.listeners), 0);
      await assert.rejects(probeSubmit(), /probe reached a submit handler/);
      assert.equal(await page.evaluate(() => globalThis.__retainedSubmitCalls), 0);
    }
    await form.evaluate((form) => { form.onsubmit = null; });
    const wrap = await root.evaluateHandle((root) => {
      const element = document.createElement("div");
      element.append(root);
      element.onsubmit = () => {
        globalThis.__retainedSubmitCalls++;
        element.onsubmit = null;
      };
      return element;
    });
    await assert.rejects(probeSubmit(), /probe reached a submit handler/);
    assert.equal(await page.evaluate(() => globalThis.__retainedSubmitCalls), 0);
    await wrap.evaluate((element) => { element.onsubmit = null; });
    const hidden = await root.evaluateHandle((root) => {
      const shadow = root.querySelector(".marketplace__alert").attachShadow({ mode: "closed" });
      const element = shadow.appendChild(document.createElement("div"));
      element.appendChild(document.createElement("slot"));
      element.onsubmit = () => {
        globalThis.__retainedSubmitCalls++;
        element.onsubmit = null;
      };
      return element;
    });
    assert.equal(await form.evaluate((form) => form.assignedSlot), null);
    await form.evaluate((form) => { form.dispatchEvent = () => true; });
    await assert.rejects(probeSubmit(), /probe reached a submit handler/);
    assert.equal(await page.evaluate(() => globalThis.__retainedSubmitCalls), 0);
    await hidden.evaluate((element) => { element.onsubmit = null; });
    const { probe, submitted } = await probeSubmit();
    assert.equal(probe.owned.listeners, 0);
    assert.match(probe.before, />Original</);
    assert.equal(probe.before, probe.after);
    assert.equal(probe.after, submitted);
    await assert.rejects(observeRetiredLivewireSubmit(page, () => page.evaluate(() => { debugger; })),
      /unrelated debugger pause/);
  } finally { await browser.close(); }
});

test("the retired declaration does not excuse a missing component proof or a live probe", () => {
  const counts = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
  const snapshot = (at, connected) => ({ at, component: "old", scope: "item", connected, registered: connected });
  const cleanup = {
    before: { scope: "item", realm: "realm", at: 1 }, after: { scope: "home", realm: "realm" },
    navigation: { at: 5, path: "/", via: "native-header-link" }, released: { at: 6, realm: "realm", scope: "home" },
    dom: { scope: "item", livewireDeclaration: true, enhancementUnavailable: true,
      form: { method: "POST", action: "/item", fields: ["email"], enhancement: null } },
    retired: { scope: "item", connected: false, owned: counts },
    probe: { scope: "item", at: 8, afterAt: 14, livewireSubmit: true, livewireNativeHandlerAbsent: true, owned: counts, afterResources: counts, requests: [], errors: [],
      beforeSha256: "a".repeat(64), immediateSha256: "a".repeat(64), afterSha256: "a".repeat(64) },
    livewireForm: { before: snapshot(3, true), released: snapshot(7, false), final: snapshot(12, false) },
  };
  const last = { scope: "item", native: { form: { method: "POST", action: "/item", fields: ["email"], binding: "wire:submit", component: "old" },
    components: ["old", "other"] } };
  const observationMs = 4;
  const replay = (value = cleanup, document = last) => releasedLivewireForm(value, document, observationMs);
  const mode = { app: "laravel", js: true, architecture: "livewire" };
  assert.equal(replay(), true);
  assert.equal(lacksLivewireRetirement(cleanup, last, mode, observationMs), false);
  assert.equal(lacksLivewireRetirement(cleanup, last, { ...mode, js: false }, observationMs), false);
  for (const change of [
    (v) => { delete v.livewireForm.released; },
    (v) => { v.livewireForm.final.component = "other"; },
    (v) => { v.livewireForm.final.registered = true; },
    (v) => { v.livewireForm.before.at = v.navigation.at; },
    (v) => { v.livewireForm.released.at = v.probe.at + 1; },
    (v) => { v.livewireForm.final.scope = "home"; },
    (v) => { v.livewireForm.final.at = v.probe.at; },
    (v) => { v.livewireForm.final.at = v.probe.afterAt + 1; },
    (v) => { v.after.realm = "other"; },
    (v) => { v.dom.livewireDeclaration = false; },
    (v) => { v.dom.enhancementUnavailable = false; },
    (v) => { v.dom.form.enhancement = { transport: "livewire" }; },
    (v) => { v.dom.form.fields.push("unexpected"); },
    (v) => { v.dom.form.action = "/other"; },
    (v) => { v.dom.form.method = "GET"; },
    (v) => { delete v.probe.livewireSubmit; },
    (v) => { delete v.probe.livewireNativeHandlerAbsent; },
    (v) => { v.probe.owned.listeners = 1; },
    (v) => { v.probe.afterSha256 = "b".repeat(64); },
    (v) => { v.probe.requests.push({}); },
  ]) {
    const value = structuredClone(cleanup);
    change(value);
    assert.equal(replay(value), false, String(change));
    assert.equal(lacksLivewireRetirement(value, last, mode, observationMs), true, String(change));
  }
  assert.equal(replay(cleanup, { native: { form: { binding: "wire:submit" }, components: ["other"] } }), false);
  const differentOwner = structuredClone(last);
  differentOwner.native.form.component = "other";
  assert.equal(replay(cleanup, differentOwner), false, "a component elsewhere on the same page cannot stand in for the form owner");
  assert.equal(replay(cleanup, { ...last, scope: "other" }), false, "the connected form must belong to the scope that retired");
});

test("project only the mounted Livewire form's observed same-origin update endpoint for JS", () => {
  const mode = { app: "laravel", js: true, architecture: "livewire" };
  const native = { components: ["owner", "other"], form: { component: "owner", binding: "wire:submit", method: "POST",
    action: "/marketplace/item_1", fields: ["email", "target_price"], updatePath: "/livewire-0123abcd/update" } };
  const projected = projectForm(native, mode);
  assert.equal(projected.action, native.form.action);
  assert.deepEqual(projected.enhancement, { path: native.form.updatePath, transport: "livewire" });
  assert.equal(projectForm(native, { ...mode, js: false }).enhancement, null);
  assert.equal(projectForm(native, { ...mode, architecture: "blade" }).enhancement, null);
  for (const changes of [{ component: "absent" }, { binding: null }, { method: "GET" }, { updatePath: null },
    { updatePath: "//elsewhere.test/update" }, { updatePath: "/update?key=private" }, { updatePath: "/bad\\update" }]) {
    assert.equal(projectForm({ ...native, form: { ...native.form, ...changes } }, mode).enhancement, null);
  }
  const form = { ...native.form, updateUrlSha256: "a".repeat(64) };
  const documentSha256 = "b".repeat(64), clock = { timeOrigin: 1000 };
  const row = { formBefore: form, livewireSubmit: { at: 1011, component: "owner", documentSha256 },
    dispatchStartedAt: 10, timing: { settledObservedMs: 4 } };
  const post = { method: "POST", path: native.form.updatePath, transport: "livewire", components: ["owner"],
    livewireSaveComponent: "owner", urlSha256: form.updateUrlSha256, livewireRequest: { at: 1012, documentSha256 } };
  const lacks = (p = post, r = row) => lacksLivewireWrite({ native }, r, p, mode, clock);
  assert.equal(lacks(), false);
  assert.equal(lacks({ ...post, components: ["other"] }), true);
  assert.equal(lacks(post, { ...row, formBefore: { ...form, component: "other" } }), true);
  assert.equal(lacks({ ...post, path: native.form.action }), true);
  assert.equal(lacks({ ...post, livewireSaveComponent: null }), true);
  assert.equal(lacks({ ...post, urlSha256: "c".repeat(64) }), true);
  assert.equal(lacks({ ...post, livewireRequest: { at: 1010, documentSha256 } }), true);
  assert.equal(lacks({ ...post, livewireRequest: { at: 1015, documentSha256 } }), true);
  assert.equal(lacks({ ...post, livewireRequest: { at: 1012, documentSha256: "c".repeat(64) } }), true);
  assert.equal(lacks(post, { ...row, livewireSubmit: null }), true);
});

test("Chromium binds a Livewire save to the observed update URL without retaining the URL or call arguments", async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    const origin = "http://127.0.0.1:8570", update = "/livewire-0123abcd/update";
    await page.route(origin + "/**", (route) => route.request().method() === "POST" ? route.fulfill({ json: {} })
      : route.fulfill({ contentType: "text/html", body: '<article class="marketplace"><section wire:id="owner" class="marketplace__alert">'
        + '<form method="post" action="/item" wire:submit="save"><input name="email" wire:model="email">'
        + '<button type="submit">Save</button></form></section></article>'
        + '<script type="application/json" data-update-uri="' + update + '">{}</script>' }));
    await page.goto(origin + "/item");
    const previous = { native: await page.evaluate(nativeDOM) };
    assert.ok(!Object.hasOwn(previous.native.form, "livewireUpdateURL"), "ordinary DOM reads are unchanged");
    const form = await nativeForm(page, await page.evaluate(nativeDOM, true), "laravel", true, null);
    assert.equal(form.updateUrlSha256, createHash("sha256").update(origin + update).digest("hex"));
    assert.ok(!Object.hasOwn(form, "livewireUpdateURL"));
    const network = observeNetwork(page), mode = { app: "laravel", js: true, architecture: "livewire" };
    network.bindForm(form);
    const cdp = await page.context().newCDPSession(page);
    const observe = async (path, calls, trigger) => {
      const finish = await observeLivewireSubmit(cdp, form);
      const offset = network.rows.length, dispatchStartedAt = performance.now();
      await page.evaluate(async ({ path, calls, trigger }) => {
        const snapshot = JSON.stringify({ memo: { id: "owner" }, data: { email: "fixture@example.test" } });
        const send = () => fetch(path, { method: "POST", headers: { "content-type": "application/json", "x-livewire": "" },
          body: JSON.stringify({ components: [{ snapshot, updates: {}, calls }] }) });
        if (trigger === "fetch") await send();
        else {
          const form = document.querySelector("form");
          form.addEventListener("submit", (event) => { event.preventDefault(); void send(); }, { once: true });
          if (trigger === "synthetic") form.dispatchEvent(new SubmitEvent("submit", { cancelable: true, submitter: form.querySelector("button") }));
        }
      }, { path, calls, trigger });
      if (trigger === "click") await page.getByRole("button").click();
      await network.settle(offset, dispatchStartedAt + 5000, true);
      await network.drain();
      const row = { formBefore: form, livewireSubmit: await finish?.(), dispatchStartedAt,
        timing: { settledObservedMs: performance.now() - dispatchStartedAt } };
      return lacksLivewireWrite(previous, row, network.rows.at(-1), mode, performance);
    };
    const save = [{ method: "save", params: [] }];
    assert.equal(await observe(update, save, "click"), false);
    assert.equal(await observe(update, save, "fetch"), true);
    assert.equal(await observe(update, save, "synthetic"), true);
    assert.equal(await observe(update + "?token=DO_NOT_RETAIN", save, "click"), true);
    assert.equal(await observe(update, [], "click"), true);
    assert.equal(await observe(update, [{ method: "save", params: ["DO_NOT_RETAIN"] }], "click"), true);
    await page.evaluate(() => document.querySelector("form").setAttribute("wire:submit", "refresh"));
    assert.equal(await observe(update, save, "click"), true);
    assert.ok(!JSON.stringify(network.rows).includes("DO_NOT_RETAIN"));
    await page.evaluate(() => document.querySelector("script[data-update-uri]").setAttribute("data-update-uri", "/update?token=DO_NOT_RETAIN"));
    assert.equal((await nativeForm(page, await page.evaluate(nativeDOM, true), "laravel", true, null)).updateUrlSha256, null);
  } finally { await browser.close(); }
});

test("React Marketplace cleanup names only the exact marked loopback Home URL", () => {
  const home = "http://127.0.0.1:8099/";
  assert.equal(replacementHomeURL(home + "?marketplace-cleanup=1"), true);
  for (const url of [home, home + "?marketplace-cleanup=0", home + "?marketplace-cleanup=1&x=2",
    home + "?marketplace-cleanup=1#fragment", "http://foreign.example/?marketplace-cleanup=1"])
    assert.equal(replacementHomeURL(url), false, url);
});

test("initial React snapshot waits for the hydration commit within the action budget", async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    await page.setContent('<input value="before">');
    await page.evaluate(() => {
      globalThis.__hydratedAt = performance.now() + 60000;
      setTimeout(() => {
        document.querySelector("input").setAttribute("value", "committed");
        globalThis.__hydratedAt = performance.now();
      }, 100);
    });
    await waitForInitialReactHydration(page, performance.now() + 3000);
    assert.equal(await page.locator("input").getAttribute("value"), "committed");
    await page.evaluate(() => { delete globalThis.__hydratedAt; });
    await assert.rejects(waitForInitialReactHydration(page, performance.now() + 150), /within the action deadline/);
  } finally { await browser.close(); }
});

test("same-document Leptos Home waits for the shelf and reads the declaration from the retired form", { timeout: 15000 }, async () => {
  const path = "/marketplace/en-US/item_1", marker = "data-leptos-alert-action", endpoint = "/api/marketplace-alert";
  const server = createServer((req, res) => {
    if (req.url === "/shelf") {
      setTimeout(() => res.writeHead(200, { "content-type": "text/plain" }).end("Shelf ready"), 500);
      return;
    }
    res.writeHead(200, { "content-type": "text/html" }).end(`<!doctype html><html lang="en-US">
      <header><a href="/">Home</a></header><main><article class="marketplace">
      <h1>Item</h1>
      <section class="marketplace__listings"><form><label>Seller<input name="seller"></label>
        <label>Sort<select name="sort"><option>Default</option></select></label><button type="submit">Apply</button></form>
        <table><tbody></tbody></table></section>
      <section class="marketplace__offers"><table><tbody></tbody></table></section>
      <section class="marketplace__details"><dl></dl><p>Description</p></section>
      <section class="marketplace__contents"></section><section class="marketplace__included"></section>
      <section class="marketplace__alert"><form method="post" action="${path}?seller=&amp;sort=asc" ${marker}="${endpoint}">
        <label>Email<input name="email"></label><label>Target<input name="target_price"></label><button type="submit">Submit</button>
      </form></section><p class="marketplace__message"></p></article></main>
      <script>
      // The real live reader recognizes the declaration; there is no submit handler.
      // wasm_bindgen
      document.querySelector("a").addEventListener("click", async (event) => {
        event.preventDefault(); history.pushState(null, "", "/");
        document.querySelector("article").remove();
        const label = await (await fetch("/shelf", { method: "POST" })).text();
        const shelf = document.createElement("ul"), item = document.createElement("li");
        shelf.className = "item-list__list"; item.textContent = label;
        shelf.append(item); document.querySelector("main").append(shelf);
      });
      </script>`);
  }).listen(0, "127.0.0.1");
  await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const context = await browser.newContext();
    await context.addInitScript(installResourceObserver, "leptos");
    const page = await context.newPage(), cdp = await context.newCDPSession(page);
    const network = observeNetwork(page);
    const url = `http://127.0.0.1:${server.address().port}${path}`;
    const action = url + "?seller=&sort=asc";
    await page.goto(url);
    await page.waitForLoadState("networkidle");
    const root = await page.locator("article.marketplace").elementHandle();
    const native = await page.evaluate(nativeDOM);
    const live = await nativeForm(page, native, "leptos", true);
    assert.equal(live.leptosAction, endpoint);
    assert.equal(live.enhancement.transport, "fetch");
    const cleanup = await new ResourceAudit(page, cdp, true).cleanup({
      timeoutMs: 3000, observationMs: 10, network, runtimeErrors: [], leptosHome: true,
    });
    assert.equal(cleanup.after.unattributed.pendingTasks, 0);
    assert.deepEqual(cleanup.requests.map((r) => [r.path, r.status, r.completed]), [["/shelf", 200, true]]);
    assert.deepEqual(cleanup.probe.requests, []);
    assert.equal(cleanup.outcome, "observed", cleanup.failures.join("; "));
    assert.equal(cleanup.domError, undefined);
    assert.deepEqual(cleanup.dom.form, {
      method: live.method, action: live.action, fields: live.fields,
      enhancement: { path: live.enhancement.path, transport: live.enhancement.transport },
    });
    assert.equal(cleanup.dom.enhancementUnavailable, false);
    const actionSha256 = createHash("sha256").update(action).digest("hex");
    assert.equal(cleanup.leptosBeforeActionSha256, actionSha256);
    assert.equal(cleanup.dom.leptosActionSha256, actionSha256);
    const metadata = { path, locale: "en-US", leptos: { document: url, action } };
    const read = (data = metadata) => root.evaluate(readRetiredDOM, data);
    assert.equal((await read({ path, locale: "en-US" })).form.enhancement, null, "no JS or another adapter must not interpret the marker");
    const update = (name, value) => root.evaluate((article, [key, next]) => {
      const form = article.querySelector(".marketplace__alert form");
      if (next === null) form.removeAttribute(key);
      else form.setAttribute(key, next);
    }, [name, value]);
    await update("wire:submit", "save");
    assert.equal((await read()).enhancementUnavailable, true, "unknown live bindings stay unavailable");
    await update("wire:submit", null);
    for (const changed of [null, "/api/other", "https://other.invalid" + endpoint]) {
      await update(marker, changed);
      await assert.rejects(read(), /Retired Leptos form declaration changed/);
    }
    await update(marker, endpoint);
    for (const changed of [null, "https://other.invalid" + path, path, path + "?seller=changed&sort=asc", "/marketplace/en-US/item_2"]) {
      await update("action", changed);
      await assert.rejects(read(), /Retired (?:native form action|Leptos form declaration) changed/);
    }
    await update("action", action);
    await update("method", "get");
    await assert.rejects(read(), /Retired Leptos form declaration changed/);
    await root.dispose();
  } finally {
    await browser?.close();
    await new Promise((resolve) => server.close(resolve));
  }
});

test("the Leptos Window probe observes a real retained callback mutating the old root", { timeout: 30000 }, async () => {
  const server = createServer((_, res) => res.writeHead(200, { "content-type": "text/html" }).end(`<!doctype html>
    <header><a href="/">Home</a></header><article class="marketplace"></article>
    <script>
    const old = document.querySelector("article");
    window.addEventListener("click", () => {});
    window.addEventListener("popstate", () => {});
    window.addEventListener("click", (e) => {
      if (e.target === window && !old.isConnected) old.dataset.retained = "yes";
    });
    document.querySelector("a").addEventListener("click", (e) => {
      e.preventDefault(); history.pushState(null, "", "/"); old.remove();
    });
    </script>`)).listen(0, "127.0.0.1");
  await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const context = await browser.newContext();
    await context.addInitScript(installResourceObserver, "leptos");
    const page = await context.newPage(), cdp = await context.newCDPSession(page);
    const network = observeNetwork(page);
    await page.goto(`http://127.0.0.1:${server.address().port}/marketplace/en-US/item_1`);
    const cleanup = await new ResourceAudit(page, cdp, true).cleanup({ timeoutMs: 3000, observationMs: 10, network, runtimeErrors: [] });
    assert.equal(cleanup.outcome, "failed");
    assert.match(cleanup.failures.join(" "), /Retired native DOM changed/);
    assert.equal(cleanup.retired.connected, false);
    assert.equal(cleanup.after.unattributed.listeners, 3);
    assert.equal(cleanup.probe.resources.unattributed.listeners, 3);
    assert.deepEqual(cleanup.probe.windowEvents, ["click", "popstate"]);
    assert.notEqual(cleanup.probe.beforeSha256, cleanup.probe.immediateSha256);
  } finally {
    await browser?.close();
    await new Promise((resolve) => server.close(resolve));
  }
});

test("unattributed details omit a collected listener target and keep a live one", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    const page = await context.newPage();
    await page.goto("data:text/html,<article class=marketplace></article>");
    const listeners = () => page.evaluate(() => {
      const sample = globalThis.__fullstackBrowserAudit.checkpoint();
      return { count: sample.unattributed.listeners, details: sample.unattributedDetails.filter((r) => r.kind === "listeners") };
    });
    await page.evaluate(() => {
      const live = new EventTarget();
      live.addEventListener("live", () => {});
      window.listenerTargets = { live };
    });
    const live = await listeners();
    assert.equal(live.count, 1);
    assert.equal(live.details.length, 1);
    await page.evaluate(() => {
      const orphan = new EventTarget();
      orphan.addEventListener("orphan", () => {});
      Object.assign(window.listenerTargets, { orphan, witness: new WeakRef(orphan) });
    });
    const both = await listeners();
    assert.equal(both.count, 2);
    assert.equal(both.details.length, 2);
    assert.deepEqual(both.details[0], live.details[0]);
    assert.notDeepEqual(both.details[1], live.details[0]);
    await page.evaluate(() => { delete window.listenerTargets.orphan; });
    const cdp = await context.newCDPSession(page);
    await cdp.send("HeapProfiler.collectGarbage");
    await cdp.send("HeapProfiler.collectGarbage");
    assert.equal(await page.evaluate(() => window.listenerTargets.witness.deref() === undefined), true);
    assert.deepEqual(await listeners(), live);
  } finally { await browser.close(); }
});

test("Corten history listeners bind only to the exact live native entry", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver, true);
    const page = await context.newPage();
    await page.route("http://127.0.0.1/**", (route) => route.fulfill({ contentType: "text/html", body: "<article class=marketplace></article>" }));
    await page.goto("http://127.0.0.1/marketplace/en-US/item_1");
    const read = () => page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint());
    await page.evaluate(() => {
      history.pushState({}, "", "?before");
      const entry = navigation.currentEntry;
      const lookalike = new EventTarget();
      Object.defineProperty(lookalike, "key", { value: entry.key });
      window.historyControl = { entry, lookalike };
      entry.addEventListener("dispose", () => {});
      entry.addEventListener("other-event", () => {});
      lookalike.addEventListener("dispose", () => {});
    });
    const first = await read();
    assert.equal(first.unattributed.listeners, 3);
    const targets = (s) => s.unattributedDetails.map((row) => row.documentTarget);
    const [entry, unrelated, forged] = targets(first);
    assert.equal(entry?.[2], "history-entry");
    assert.equal(unrelated, undefined);
    assert.equal(forged, undefined);
    assert.equal(await page.evaluate(() => {
      history.replaceState({}, "", "?after");
      return navigation.entries().includes(window.historyControl.entry);
    }), false);
    const after = await read();
    assert.equal(after.realm, first.realm);
    assert.equal(after.unattributed.listeners, 3, "a strongly held retired entry is not erased");
    assert.deepEqual(targets(after), [undefined, undefined, undefined]);
  } finally { await browser.close(); }
});

test("Corten history receipts bind repeated checkpoints to the native executing module", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  const script = `history.pushState({}, "", "?history");
navigation.currentEntry.addEventListener("dispose", () => {});`;
  try {
    const context = await browser.newContext(), page = await context.newPage();
    await page.route("http://127.0.0.1/**", (route) => new URL(route.request().url()).pathname === "/history.mjs"
      ? route.fulfill({ contentType: "text/javascript", body: script })
      : route.fulfill({ contentType: "text/html", body: '<article class=marketplace></article><script type=module src="/history.mjs"></script>' }));
    const cdp = await context.newCDPSession(page), lifecycle = new PlatformLifecycle(cdp);
    await lifecycle.enable(); await lifecycle.enableDomains();
    await lifecycle.observeCortenRegistrations(`(${installResourceObserver.toString()})(true);`);
    const resources = new ResourceAudit(page, cdp, true, lifecycle);
    await page.goto("http://127.0.0.1/marketplace/en-US/item_1");
    const first = await resources.checkpoint(), second = await resources.checkpoint();
    const a = await lifecycle.cortenResourceReceipt(first), b = await lifecycle.cortenResourceReceipt(second);
    assert.equal(a?.scriptSha256, createHash("sha256").update(script).digest("hex"));
    assert.equal(a.registrations.length, 1);
    assert.deepEqual(a.registrations[0].slice(3), ["history-entry", 1, 24]);
    assert.deepEqual(a.registrations, b?.registrations);
    assert.equal(a.observer, first.observer);
    assert.equal(b.observer, second.observer);
    assert.notEqual(a.observer, b.observer);
    await page.evaluate(() => navigation.currentEntry.addEventListener("dispose", () => {}));
    assert.equal(await lifecycle.cortenResourceReceipt(await resources.checkpoint()), null, "an unrelated executing script must not borrow the recorded module");
  } finally { await browser.close(); }
});

test("Astro can still prove its module after many harness evaluations", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  const script = 'window.addEventListener("popstate", () => {});';
  try {
    const context = await browser.newContext(), page = await context.newPage();
    await page.route("http://127.0.0.1/**", (route) => new URL(route.request().url()).pathname === "/router.mjs"
      ? route.fulfill({ contentType: "text/javascript", body: script })
      : route.fulfill({ contentType: "text/html", body: '<article class=marketplace></article><script type=module src="/router.mjs"></script>' }));
    const cdp = await context.newCDPSession(page), lifecycle = new PlatformLifecycle(cdp);
    await lifecycle.enable(); await lifecycle.enableDomains();
    await lifecycle.observeCortenRegistrations(`(${installResourceObserver.toString()})(true);`, "astro");
    const resources = new ResourceAudit(page, cdp, true, lifecycle);
    await page.goto("http://127.0.0.1/marketplace/en-US/item_1");
    const receipt = () => resources.checkpoint().then((sample) => lifecycle.documentResourceReceipt(sample));
    const before = await receipt();
    assert.equal(before?.scriptSha256, createHash("sha256").update(script).digest("hex"));
    for (let i = 0; i < 140; i++) await page.evaluate(String(i));
    assert.deepEqual((await receipt())?.registrations, before.registrations);
    await page.evaluate(() => window.addEventListener("load", () => {}));
    assert.equal(await receipt(), null, "a harness callback must not borrow the module identity");
  } finally { await browser.close(); }
});

test("Astro's native fetch caller must be the served module, not a separate script with its URL", { timeout: 30000 }, async () => {
  const start = "/marketplace/en-US/item_1", destination = "/marketplace/en-US/item_2";
  const source = `window.addEventListener("popstate", () => {});
    window.getItem = async () => {
      const path = ${JSON.stringify(destination)};
      await (await fetch(path)).text();
      history.pushState({}, "", path);
    };`;
  const sha256 = (text) => createHash("sha256").update(text).digest("hex");
  const server = createServer((req, res) => req.url === astroClientRouterPath
    ? res.writeHead(200, { "content-type": "text/javascript" }).end(source)
    : res.writeHead(200, { "content-type": "text/html" }).end(`<article class="marketplace"></article><script type="module" src="${astroClientRouterPath}"></script>`));
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch();
    const page = await browser.newPage(), cdp = await page.context().newCDPSession(page);
    const lifecycle = new PlatformLifecycle(cdp, null, { javaScriptEnabled: true, astroHistory: true });
    const network = observeNetwork(page), calls = [];
    cdp.on("Network.requestWillBeSent", (e) => {
      if (e.type === "Fetch" && new URL(e.request.url).pathname === destination)
        calls.push(e.initiator.stack.callFrames.find((frame) => frame.url.endsWith(astroClientRouterPath)));
    });
    await lifecycle.enable(); network.attachCDP(cdp, lifecycle); await lifecycle.enableDomains();
    await lifecycle.observeCortenRegistrations(`(${installResourceObserver.toString()})(true);`, "astro");
    const audit = new ResourceAudit(page, cdp, true, lifecycle), origin = `http://127.0.0.1:${server.address().port}`;
    await page.goto(origin + start);
    await network.drain();
    const receipt = await lifecycle.documentResourceReceipt(await audit.checkpoint());
    await page.evaluate(({ destination, url }) => (0, eval)(`fetch(${JSON.stringify(destination)}).then((r) => r.text())\n//# sourceURL=${url}`),
      { destination, url: origin + astroClientRouterPath });
    await page.evaluate(() => globalThis.getItem());
    await cdp.send("Page.getNavigationHistory");
    const [other, genuine] = lifecycle.events.filter((e) => e.event === "Network.requestWillBeSent" && e.type === "Fetch" && e.path === destination);
    assert.equal(calls.length, 2);
    assert.equal(calls[0].url, calls[1].url);
    assert.notEqual(calls[0].scriptId, calls[1].scriptId);
    assert.equal(other.astroInitiator, undefined, "identical displayed URL cannot credit another script ID");
    const served = lifecycle.events.find((e) => e.event === "native-response-body" && e.urlSha256 === sha256(calls[0].url));
    assert.equal(genuine.astroInitiator?.scriptId, calls[1].scriptId);
    assert.equal(genuine.astroInitiator.scriptId, receipt.scriptId);
    assert.equal(genuine.astroInitiator.scriptSha256, sha256(source));
    assert.equal(genuine.astroInitiator.scriptSha256, served.bodySha256);
    assert.equal(genuine.astroInitiator.uniqueId, receipt.uniqueId);
    const [final, duplicate] = lifecycle.events.filter((e) => e.event === "Page.navigatedWithinDocument");
    assert.equal(duplicate, undefined);
    assert.equal(final?.navigationType, "historyApi");
    assert.equal(final.loader, receipt.loader);
    assert.equal(final.urlSha256, sha256(origin + destination));
  } finally { await browser?.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
});

test("Corten hover timer receipts bind a one-shot clock until it is released", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  const script = `document.addEventListener("click", () => {
  window.timer = setTimeout(() => {}, 65);
  window.interval = setInterval(() => {}, 65);
});`;
  try {
    const context = await browser.newContext(), page = await context.newPage();
    await page.route("http://127.0.0.1/**", (route) => new URL(route.request().url()).pathname === "/timer.mjs"
      ? route.fulfill({ contentType: "text/javascript", body: script })
      : route.fulfill({ contentType: "text/html", body: '<article class=marketplace></article><script type=module src="/timer.mjs"></script>' }));
    const cdp = await context.newCDPSession(page), lifecycle = new PlatformLifecycle(cdp);
    await lifecycle.enable(); await lifecycle.enableDomains();
    await lifecycle.observeCortenRegistrations(`(${installResourceObserver.toString()})(true);`);
    await page.goto("http://127.0.0.1/marketplace/en-US/item_1");
    const pair = await page.evaluate(() => {
      document.dispatchEvent(new Event("click"));
      const active = globalThis.__fullstackBrowserAudit.checkpoint();
      clearTimeout(window.timer);
      const intervalOnly = globalThis.__fullstackBrowserAudit.checkpoint();
      clearInterval(window.interval);
      return [active, intervalOnly];
    });
    const [active, intervalOnly] = pair;
    assert.equal(active.unattributed.timers, 2);
    assert.equal(intervalOnly.unattributed.timers, 1);
    assert.deepEqual(active.unattributedDetails.filter((r) => r.kind === "timers").map((r) => r.documentTarget?.[2]),
      ["one-shot-clock", undefined]);
    assert.equal(intervalOnly.unattributedDetails.find((r) => r.kind === "timers").documentTarget, undefined);
    await lifecycle.bindRealm(active.realm);
    const sample = { ...active, observer: "fixture-active",
      unattributedDetails: active.unattributedDetails.filter((r) => r.documentTarget) };
    const receipt = await lifecycle.cortenResourceReceipt(sample);
    assert.equal(receipt?.scriptSha256, createHash("sha256").update(script).digest("hex"));
    assert.deepEqual(receipt.registrations.find((r) => r[0] === "timers").slice(3), ["one-shot-clock", 1, 17]);
    assert.equal(await lifecycle.cortenResourceReceipt({ ...active, observer: "fixture-with-interval" }), null);
  } finally { await browser.close(); }
});

test("SvelteKit registration receipts bind each live listener and one-shot timer to its own module", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  const modules = {
    "/router.mjs": 'window.addEventListener("popstate", () => {}); setTimeout(() => {}, 3600000);',
    "/forms.mjs": 'document.addEventListener("reset", () => {});',
  };
  try {
    const context = await browser.newContext(), page = await context.newPage();
    await page.route("http://127.0.0.1/**", (route) => {
      const path = new URL(route.request().url()).pathname;
      return Object.hasOwn(modules, path) ? route.fulfill({ contentType: "text/javascript", body: modules[path] })
        : route.fulfill({ contentType: "text/html",
          body: '<article class=marketplace></article><script type=module src="/router.mjs"></script><script type=module src="/forms.mjs"></script>' });
    });
    const cdp = await context.newCDPSession(page), lifecycle = new PlatformLifecycle(cdp);
    await lifecycle.enable(); await lifecycle.enableDomains();
    await lifecycle.observeCortenRegistrations(`(${installResourceObserver.toString()})("sveltekit");`, "sveltekit");
    const resources = new ResourceAudit(page, cdp, true, lifecycle);
    await page.goto("http://127.0.0.1/marketplace/en-US/item_1");
    const sample = await resources.checkpoint(), receipt = await lifecycle.svelteKitResourceReceipt(sample);
    const digest = source => createHash("sha256").update(source).digest("hex");
    assert.equal(receipt?.observer, sample.observer);
    assert.deepEqual(receipt.registrations.map(([kind, , , target, , , , hash]) => [kind, target, hash]), [
      ["listeners", "window", digest(modules["/router.mjs"])],
      ["timers", "one-shot-clock", digest(modules["/router.mjs"])],
      ["listeners", "document", digest(modules["/forms.mjs"])],
    ]);
    await page.evaluate(() => {
      // Chromium reports each unique evaluated expression to the debugger. None
      // is the installed observer or an executing module that can prove a registration.
      for (let i = 0; i < 150; i++) new Function(`return ${i}`)();
    });
    const afterEvaluations = await lifecycle.svelteKitResourceReceipt(await resources.checkpoint());
    assert.deepEqual(afterEvaluations?.registrations, receipt.registrations);
    await page.evaluate(() => { window.badTimer = setInterval(() => {}, 3600000); });
    assert.equal(await lifecycle.svelteKitResourceReceipt(await resources.checkpoint()), null);
    await page.evaluate(() => {
      clearInterval(window.badTimer);
      window.badTimer = setTimeout(() => {}, 3600000);
    });
    assert.equal(await lifecycle.svelteKitResourceReceipt(await resources.checkpoint()), null,
      "an unbound console or inline caller cannot borrow a known module");
  } finally { await browser.close(); }
});

test("Hotwire claims the exact current owner, not another callback from the same code", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  const turbo = `function create() {
    const clickCaptured = () => {};
    window.addEventListener("click", clickCaptured);
    return { clickCaptured };
  }
  window.Turbo = { session: { linkClickObserver: create() } };
  window.otherObserver = create();
  class AlertFrame extends HTMLElement {
    constructor() {
      super();
      const linkClicked = () => {};
      this.delegate = { linkInterceptor: { linkClicked } };
      document.addEventListener("turbo:click", linkClicked);
    }
  }
  customElements.define("turbo-frame", AlertFrame);`;
  const stimulus = `const mutationObserver = new MutationObserver(() => {});
    mutationObserver.observe(document.documentElement, { childList: true, subtree: true });
    window.Stimulus = { router: { scopeObserver: { valueListObserver: { tokenListObserver: { attributeObserver: { elementObserver: { mutationObserver } } } } } } };`;
  try {
    const context = await browser.newContext(), page = await context.newPage();
    await page.route("http://127.0.0.1/**", (route) => {
      const path = new URL(route.request().url()).pathname;
      if (path === "/turbo.mjs" || path === "/stimulus.mjs")
        return route.fulfill({ contentType: "text/javascript", body: path === "/turbo.mjs" ? turbo : stimulus });
      return route.fulfill({ contentType: "text/html",
        body: '<article class=marketplace><turbo-frame id=marketplace-alert></turbo-frame></article><script type=module src="/turbo.mjs"></script><script type=module src="/stimulus.mjs"></script>' });
    });
    const cdp = await context.newCDPSession(page), lifecycle = new PlatformLifecycle(cdp);
    await lifecycle.enable(); await lifecycle.enableDomains();
    await lifecycle.observeCortenRegistrations(hotwireResourceObserverSource, "hotwire");
    const resources = new ResourceAudit(page, cdp, true, lifecycle);
    await page.goto("http://127.0.0.1/marketplace/en-US/item_1");
    const sample = await resources.checkpoint(), receipt = await lifecycle.hotwireResourceReceipt(sample);
    const digest = source => createHash("sha256").update(source).digest("hex");
    assert.equal(receipt?.observer, sample.observer);
    assert.deepEqual(receipt.registrations.map(([kind, , , target, , , , hash]) => [kind, target, hash]), [
      ["listeners", "window", digest(turbo)],
      ["listeners", "window", digest(turbo)],
      ["listeners", "document", digest(turbo)],
      ["subscriptions", "document-element", digest(stimulus)],
    ]);
    const [stock, other, frame, observer] = receipt.registrations;
    assert.deepEqual(stock.slice(3), other.slice(3), "Negative must register the same event from the same call site");
    const names = snapshot => snapshot.hotwireOwnerClaims.map(([id, slot]) => [id, hotwireResourceOwners[slot][2]]);
    assert.deepEqual(names(sample), [[stock[1], "turbo.linkClickObserver.clickCaptured"], [frame[1], "frame.linkInterceptor.linkClicked"],
      [observer[1], "stimulus.router.scopeObserver.valueListObserver.tokenListObserver.attributeObserver.elementObserver.mutationObserver"]]);
    assert.equal(await lifecycle.svelteKitResourceReceipt(sample), null);
    await page.evaluate(() => {
      window.Turbo.session = { linkClickObserver: window.otherObserver };
      document.querySelector("turbo-frame").remove();
    });
    const replaced = await resources.checkpoint();
    assert.deepEqual(names(replaced), [[observer[1], "stimulus.router.scopeObserver.valueListObserver.tokenListObserver.attributeObserver.elementObserver.mutationObserver"]]);
    assert.ok(replaced.unattributedDetails.some(({ documentTarget }) => documentTarget?.[0] === frame[1]),
      "The removed frame listener must remain visible as unclassified work");
    await page.route("**/clock.mjs", (route) => route.fulfill({
      contentType: "text/javascript", body: "setTimeout(() => {}, 3600000);",
    }));
    await page.evaluate(async () => { await import("/clock.mjs"); });
    const timed = await resources.checkpoint();
    const active = timed.unattributedDetails.filter(({ kind }) => kind === "timers");
    assert.equal(active.length, 1);
    const clock = await lifecycle.hotwireResourceReceipt({ ...timed, unattributedDetails: active });
    assert.deepEqual(clock?.registrations, [["timers", ...active[0].documentTarget, 0, 0,
      digest("http://127.0.0.1/clock.mjs"), digest("setTimeout(() => {}, 3600000);")]]);
    await page.evaluate(() => window.addEventListener("click", () => {}));
    assert.equal(await lifecycle.hotwireResourceReceipt(await resources.checkpoint()), null);
  } finally { await browser.close(); }
});

test("only connected exact document targets carry identity at the next resource checkpoint", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    const page = await context.newPage();
    await page.goto("data:text/html,<header></header><article class=marketplace></article>");
    const read = () => page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint());
    await page.evaluate(() => {
      window.shell = document.querySelector("header");
      window.shell.addEventListener("shell-control", () => {});
    });
    const first = await read();
    assert.equal(first.unattributed.listeners, 1);
    assert.equal(first.unattributedDetails[0].documentTarget[2], "connected-element");
    await page.evaluate(() => {
      window.shell.remove(); // Held strongly; the live registration must not disappear.
      document.addEventListener("new-document-control", () => {});
    });
    const later = await read();
    assert.equal(later.realm, first.realm);
    assert.equal(later.unattributed.listeners, 2);
    assert.equal(later.unattributedDetails[0].documentTarget, undefined);
    const [registration, target, kind] = later.unattributedDetails[1].documentTarget;
    assert.notEqual(registration, first.unattributedDetails[0].documentTarget[0]);
    assert.notEqual(target, first.unattributedDetails[0].documentTarget[1]);
    assert.equal(kind, "document");
  } finally { await browser.close(); }
});

test("shadow listeners bind only through their original light-document host outside Marketplace", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    const page = await context.newPage();
    await page.goto("data:text/html,<header></header><article class=marketplace></article>");
    const read = () => page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint());
    await page.evaluate(() => {
      const article = document.querySelector("article"), shell = document.querySelector("header");
      const element = (parent) => parent.appendChild(document.createElement("div"));
      const host = element(document.documentElement), root = host.attachShadow({ mode: "closed" });
      const other = element(document.documentElement).attachShadow({ mode: "open" });
      const inside = element(article).attachShadow({ mode: "open" });
      const nested = element(root).attachShadow({ mode: "open" });
      const shadow = element(root), light = element(shell), detached = document.createElement("div");
      for (const target of [shadow, light, element(inside), element(nested), detached])
        target.addEventListener("ownership-control", () => {});
      // Keep the exact objects alive when testing detachment and reattachment.
      window.control = { article, shell, host, root, other, shadow, light, detached };
    });
    const first = await read();
    assert.equal(first.unattributed.listeners, 5);
    const tuples = (sample) => sample.unattributedDetails.map((d) => d.documentTarget);
    const [shadow, light] = tuples(first);
    assert.equal(shadow?.[2], "connected-element", "exact native shadow and light host should bind");
    assert.equal(light?.[2], "connected-element");
    assert.notEqual(shadow[1], light[1]);
    const expectTargets = async (shadowTarget, lightTarget) => {
      const sample = await read();
      assert.equal(sample.realm, first.realm);
      assert.equal(sample.unattributed.listeners, 5);
      assert.deepEqual(tuples(sample), [shadowTarget, lightTarget, undefined, undefined, undefined]);
      assert.ok(sample.scopes.every((scope) => scope.owned.listeners === 0), "no listener reclassified as case-owned");
    };
    await expectTargets(shadow, light);
    await page.evaluate(() => {
      const { other, root, shadow, light, detached } = window.control;
      other.append(shadow); root.append(light, detached);
    });
    await expectTargets(undefined, undefined);
    await page.evaluate(() => {
      const { shell, shadow, light } = window.control;
      shell.append(shadow, light);
    });
    await expectTargets(undefined, light);
    await page.evaluate(() => {
      const { root, shadow } = window.control;
      root.append(shadow); shadow.remove();
    });
    await expectTargets(undefined, light);
    await page.evaluate(() => {
      const { host, root, shadow } = window.control;
      root.append(shadow); host.remove();
    });
    await expectTargets(undefined, light);
    await page.evaluate(() => {
      const { article, host } = window.control;
      const next = document.createElement("article"); next.className = "marketplace";
      article.after(next); // Do not switch the current scope to the body fallback.
      article.append(host); article.classList.remove("marketplace");
    });
    await expectTargets(undefined, light);
    await page.evaluate(() => window.control.shell.append(window.control.host));
    await expectTargets(undefined, light); // An ordinary ancestor could conceal a closed root.
    assert.equal(await page.evaluate(() => {
      const { shell, host } = window.control;
      const root = shell.attachShadow({ mode: "closed", slotAssignment: "manual" });
      const slot = root.appendChild(document.createElement("slot")); slot.assign(host);
      return slot.assignedElements().includes(host) && host.assignedSlot === null;
    }), true);
    await expectTargets(undefined, light);
    await page.evaluate(() => document.documentElement.append(window.control.host));
    await expectTargets(shadow, light);
    await page.evaluate(() => {
      const { article } = window.control; // The original tracked article no longer has its class.
      document.documentElement.append(article);
      const target = article.attachShadow({ mode: "closed" }).appendChild(document.createElement("div"));
      target.addEventListener("ownership-control", () => {});
    });
    const tracked = await read();
    assert.equal(tracked.unattributed.listeners, 6);
    assert.deepEqual(tuples(tracked), [shadow, light, undefined, undefined, undefined, undefined]);
  } finally { await browser.close(); }
});

test("shadow listener receipts refuse open, closed, and declarative Marketplace slots", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    const page = await context.newPage();
    await page.route("http://browser.test/marketplace", (route) => route.fulfill({ contentType: "text/html", body: `
      <!doctype html><article class="marketplace"></article>
      <div id="declarative"><template shadowrootmode="closed">
        <article class="marketplace"><slot style="--slot-proof: present"></slot></article>
      </template></div>` }));
    await page.goto("http://browser.test/marketplace");
    const assignments = await page.evaluate(() => {
      const element = (parent, name = "div") => parent.appendChild(document.createElement(name));
      const watch = (host) => element(host.attachShadow({ mode: "closed" })).addEventListener("ownership-control", () => {});
      const addSlot = (root) => {
        const article = element(root, "article"); article.className = "marketplace";
        return element(article, "slot");
      };
      const open = element(document.body), closed = element(document.body);
      const openSlot = addSlot(open.attachShadow({ mode: "open" }));
      const closedSlot = addSlot(closed.attachShadow({ mode: "closed" }));
      const openHost = element(open), closedHost = element(closed);
      const declarative = element(document.querySelector("#declarative"));
      const outerHost = element(document.documentElement), outerRoot = outerHost.attachShadow({ mode: "open" });
      const wrapper = element(outerRoot), innerSlot = addSlot(wrapper.attachShadow({ mode: "closed" }));
      const target = element(wrapper);
      target.addEventListener("ownership-control", () => {});
      watch(openHost); watch(closedHost); watch(declarative);
      return [openHost.assignedSlot === openSlot, closedSlot.assignedNodes()[0] === closedHost,
        closedHost.assignedSlot === null, innerSlot.assignedNodes()[0] === target, target.assignedSlot === null,
        declarative.assignedSlot === null && getComputedStyle(declarative).getPropertyValue("--slot-proof").trim() === "present"];
    });
    assert.deepEqual(assignments, [true, true, true, true, true, true]);
    const sample = await page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint());
    assert.equal(sample.unattributed.listeners, 4, "the observer must keep the unsupported listeners in the ledger");
    assert.deepEqual(sample.unattributedDetails.map((detail) => detail.documentTarget), Array(4).fill(undefined));
  } finally { await browser.close(); }
});

test("cleanup snapshots the retired scope after observing native detachment", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    const page = await context.newPage(), network = observeNetwork(page);
    await page.goto(`data:text/html,<header><a href="/">Away</a></header><article class="marketplace"></article><script>
      document.querySelector('a').addEventListener('click', e => e.preventDefault(), { once: true });
    </script>`);
    const resources = new ResourceAudit(page, await context.newCDPSession(page), true);
    const checkpoint = resources.checkpoint.bind(resources); let samples = 0;
    resources.checkpoint = async () => {
      const snapshot = await checkpoint();
      // Native detachment falls between the snapshot and the separate handle read.
      if (++samples === 2) await page.evaluate(() => document.querySelector('article').remove());
      return snapshot;
    };
    const cleanup = await resources.cleanup({ timeoutMs: 5000, observationMs: 25, network, runtimeErrors: [] });
    assert.equal(cleanup.outcome, "observed", JSON.stringify(cleanup));
    assert.notEqual(cleanup.before.scope, cleanup.after.scope);
    assert.equal(cleanup.after.scopes.find((s) => s.scope === cleanup.before.scope).connected, false);
    await context.close();
  } finally { await browser.close(); }
});

test("native cleanup samples a newly committed document only when its root is ready", { timeout: 30000 }, async (t) => {
  const browser = await chromium.launch({ headless: true });
  try {
    for (const mode of ["ready in time", "never ready", "replacement changed", "unrelated fault",
      "scope ready at load", "scope missing at deadline", "scope refresh misses deadline", "scope realm changed at load", "scope refresh fault"]) await t.test(mode, async () => {
      let landing;
      const root = '<html lang="fr"><head></head>', body = '<body><article class="marketplace">Home</article></body></html>';
      const html = root + body, delayedScope = mode.startsWith("scope ");
      const server = createServer((req, res) => {
        res.setHeader("content-type", "text/html; charset=utf-8");
        if (req.url !== "/") { res.end('<header><a href="/">Home</a></header><article class="marketplace">Item</article>'); return; }
        if (landing && (mode === "replacement changed" || mode === "scope realm changed at load")) { res.end(`<!doctype html>${html}`); return; }
        landing = res;
        // Commit and parse only a comment, with no start tag to create an HTML root.
        res.write(`<!doctype html><!--${"x".repeat(8192)}-->`);
        if (mode === "unrelated fault") res.end(html);
      });
      server.listen(0, "127.0.0.1"); await once(server, "listening");
      let context, lifecycle;
      try {
        context = await browser.newContext({ javaScriptEnabled: false });
        await context.addInitScript(installResourceObserver);
        const page = await context.newPage(), cdp = await context.newCDPSession(page), network = observeNetwork(page);
        lifecycle = new PlatformLifecycle(cdp, null, { javaScriptEnabled: false });
        await lifecycle.enable(); await lifecycle.enableDomains();
        const home = `http://127.0.0.1:${server.address().port}/`;
        await page.goto(`${home}item`);
        const resources = new ResourceAudit(page, cdp, false, lifecycle);
        const checkpoint = resources.checkpoint.bind(resources); let landingReads = 0, refreshReads = 0, partial;
        const injectFault = () => page.evaluate(() => { document.querySelector = () => { throw new Error("Unrelated resource evaluation fault"); }; });
        resources.checkpoint = async (allowRootNotReady) => {
          if (page.url() !== home) return checkpoint(allowRootNotReady);
          if (!allowRootNotReady) {
            refreshReads++;
            if (mode === "scope refresh fault") await injectFault();
            if (mode === "scope refresh misses deadline") await new Promise((resolve) => setTimeout(resolve, timeoutMs));
          }
          if (++landingReads !== 1) {
            const sample = await checkpoint(allowRootNotReady);
            if (delayedScope && !partial) {
              assert.equal(sample.scope, null, "The root-only chunk must not already have a scope");
              partial = sample;
              if (mode === "scope realm changed at load") await page.reload();
              else if (mode !== "scope missing at deadline") landing.end(body);
            }
            return sample;
          }
          if (mode === "unrelated fault") {
            await page.waitForLoadState("load");
            await injectFault();
            return checkpoint(allowRootNotReady);
          }
          assert.equal(await page.evaluate(() => document.documentElement === null), true);
          try { return await checkpoint(allowRootNotReady); }
          finally {
            if (mode === "ready in time") landing.end(html);
            if (mode === "replacement changed") await page.reload();
            if (delayedScope) {
              landing.write(root);
              await (await page.waitForFunction(() => document.documentElement?.lang === "fr" && !document.body, null, { timeout: 1000 })).dispose();
            }
          }
        };
        const timeoutMs = mode === "never ready" ? 750 : mode.includes("deadline") ? 1500 : 3000;
        const cleanup = await resources.cleanup({ timeoutMs, observationMs: 0, network, runtimeErrors: [] });
        if (delayedScope) assert.equal(partial?.scope, null, JSON.stringify(cleanup.failures));
        if (mode === "ready in time" || mode === "scope ready at load") {
          assert.equal(cleanup.outcome, "unsupported", JSON.stringify(cleanup.failures));
          assert.ok(landingReads >= 2);
          assert.deepEqual(cleanup.after.document, { path: "/", locale: "fr" });
          assert.ok(cleanup.after.scope, "The landing snapshot must name a concrete scope");
          assert.notEqual(cleanup.after.realm, cleanup.before.realm);
          assert.equal(cleanup.after.scopes.find((s) => s.scope === cleanup.after.scope)?.connected, true);
          const before = lifecycle.realms.get(cleanup.before.realm), after = lifecycle.realms.get(cleanup.after.realm);
          assert.equal(before.frame, after.frame);
          assert.notEqual(before.loader, after.loader);
          assert.notEqual(before.uniqueId, after.uniqueId);
          assert.ok(Number.isFinite(cleanup.landingSettledAt));
          assert.equal(cleanup.retired.owned, null);
          assert.equal(cleanup.probe, null);
          assert.equal(refreshReads, delayedScope ? 1 : 0);
          if (delayedScope) {
            const terminal = await checkpoint();
            assert.equal(cleanup.after.realm, partial.realm);
            assert.equal(cleanup.after.realm, terminal.realm);
            assert.equal(cleanup.after.scope, terminal.scope);
            assert.notEqual(cleanup.after.observer, partial.observer);
            assert.notEqual(cleanup.after.observer, terminal.observer);
            assert.ok(cleanup.after.at > partial.at && cleanup.after.at <= cleanup.landingSettledAt && cleanup.landingSettledAt <= terminal.at);
            assert.ok(terminal.at - cleanup.navigation.at <= timeoutMs);
          }
        } else if (delayedScope) {
          assert.equal(cleanup.outcome, "failed", `${mode} recorded ${cleanup.outcome}`);
          assert.equal(cleanup.after.scope, null);
          assert.equal(cleanup.landingSettledAt, undefined);
          assert.equal(refreshReads, mode === "scope missing at deadline" ? 0 : 1);
          assert.match(cleanup.failures.join("; "), mode === "scope missing at deadline" ? /waitForLoadState: Timeout/
            : mode === "scope refresh misses deadline" ? /Cleanup landing exceeded the request deadline/
            : mode === "scope realm changed at load" ? /Cleanup landing scope changed or is unavailable at load/ : /Unrelated resource evaluation fault/);
        } else {
          assert.equal(cleanup.outcome, "failed");
          assert.equal(cleanup.after, null);
          assert.equal(cleanup.retired, null);
          if (mode === "never ready") {
            assert.match(cleanup.failures.join("; "), /Cleanup landing document root unavailable before deadline/);
            assert.ok(landingReads >= 2);
          } else if (mode === "replacement changed") {
            assert.match(cleanup.failures.join("; "), /Cleanup landing document changed before root readiness/);
            assert.equal(landingReads, 2);
          } else {
            assert.match(cleanup.failures.join("; "), /Unrelated resource evaluation fault/);
            assert.equal(landingReads, 1);
          }
        }
      } finally {
        if (landing && !landing.writableEnded) landing.end();
        try { await lifecycle?.close(); }
        finally {
          try { await context?.close(); }
          finally { server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
        }
      }
    });
  } finally { await browser.close(); }
});

for (const scenario of ["ordinary", "Hotwire settled", "Hotwire still in-flight", "Hotwire transient contradiction"])
test(`${scenario} cleanup stores the early in-flight fetch without accepting unfinished work`, { timeout: 30000 }, async () => {
  const hotwire = scenario !== "ordinary";
  let release;
  const pending = new Promise((resolve) => { release = resolve; });
  const server = createServer(async (req, res) => {
    if (req.url === "/cleanup") { await pending; res.end("Away"); return; }
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><header><a href="/">Away</a></header><article class="marketplace"></article><script>
      document.querySelector('header a').addEventListener('click', event => {
        event.preventDefault(); history.pushState({}, '', '/'); document.querySelector('article').remove(); fetch('/cleanup');
      }, { once: true });
    </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch({ headless: true });
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    const page = await context.newPage(), network = observeNetwork(page);
    await page.goto(`http://127.0.0.1:${server.address().port}/marketplace/en-US/item_1`);
    const lifecycle = hotwire ? { async bindRealm() {}, async hotwireResourceReceipt() { return null; } } : null;
    const resources = new ResourceAudit(page, await context.newCDPSession(page), true, lifecycle);
    // Release only after a snapshot actually observes detachment and pending work.
    // A later completion must not erase that first complete retirement receipt.
    const checkpoint = resources.checkpoint.bind(resources);
    let detached = 0, contradicted;
    resources.checkpoint = async () => {
      const snapshot = await checkpoint();
      const retired = snapshot.scopes.find((s) => !s.connected);
      if (retired) {
        if (scenario !== "Hotwire still in-flight") release();
        if (++detached === 2 && scenario === "Hotwire transient contradiction") {
          retired.owned.listeners = 1;
          snapshot.unattributed.timers = 1;
          snapshot.unattributedDetails.push({ kind: "timers", source: ["at Window.<anonymous>",
            "at Re.refresh (/assets/turbo.min-9fd88cd5.js:19:1288)"] });
          contradicted = snapshot;
        }
      }
      return snapshot;
    };
    const cleanup = await resources.cleanup({ timeoutMs: scenario === "Hotwire still in-flight" ? 2000 : 5000,
      observationMs: 25, network, runtimeErrors: [], hotwire });
    const early = hotwire ? cleanup.hotwireDetachedResources : cleanup.after;
    assert.equal(early.unattributed.pendingTasks, 1);
    assert.ok(early.unattributedDetails.some((e) => e.kind === "pendingTasks" && e.source.some((s) => s.includes("fetch"))));
    if (scenario === "Hotwire settled") {
      assert.equal(cleanup.outcome, "observed", cleanup.failures.join("; "));
      assert.equal(cleanup.after.unattributed.pendingTasks, 0);
      assert.equal(cleanup.after.scope, early.scope);
      assert.ok(cleanup.after.at > early.at);
      assert.ok(cleanup.requests.some((r) => r.path === "/cleanup" && r.completed));
    } else if (scenario === "Hotwire transient contradiction") {
      assert.ok(contradicted, "Expected to observe the retired listener at the single settle");
      assert.equal(cleanup.after, contradicted);
      assert.equal(cleanup.outcome, "failed");
      assert.match(cleanup.failures.join("; "), /Unattributed native resources/);
    } else {
      assert.equal(cleanup.outcome, "failed");
      assert.equal(cleanup.after, early);
      assert.match(cleanup.failures.join("; "), hotwire ? /Native request completion not observed/ : /Unattributed native resources/);
    }
    release();
    await context.close();
  } finally {
    release(); if (browser) await browser.close();
    server.closeAllConnections(); await new Promise((resolve) => server.close(resolve));
  }
});

test("obsolete AbortSignal registrations cannot erase a replacement listener binding", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    try {
      const page = await context.newPage(); await page.goto('data:text/html,<article class="marketplace"><button>Probe</button></article>');
      for (const replacement of ["plain", "signal", "once"]) for (const capture of [false, true]) {
      const result = await page.evaluate(({ replacement, capture }) => {
        const button = document.querySelector("button"), signal = new AbortController(); let calls = 0;
        const next = new AbortController();
        const callback = () => { calls++; };
        button.addEventListener("probe", callback, { signal: signal.signal, capture });
        button.removeEventListener("probe", callback, capture);
        button.addEventListener("probe", callback, { capture, ...(replacement === "signal" ? { signal: next.signal } : {}), once: replacement === "once" });
        signal.abort(); button.removeEventListener("probe", callback, capture);
        button.dispatchEvent(new Event("probe"));
        const snapshot = __fullstackBrowserAudit.checkpoint();
        return { calls, owned: snapshot.scopes.find((s) => s.scope === snapshot.scope).owned };
      }, { replacement, capture });
      assert.equal(result.calls, 0); assert.equal(result.owned.listeners, 0);
      }
    } finally { await context.close(); }
  } finally { await browser.close(); }
});

test("observer subscriptions retain every native target and follow unobserve/disconnect exactly", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
    try {
      const page = await context.newPage();
      await page.goto('data:text/html,<article class="marketplace" id="a"></article><article class="marketplace" id="b"></article>');
      for (const kind of ["ResizeObserver", "IntersectionObserver", "MutationObserver"]) {
        assert.equal(await page.evaluate((kind) => { try { new globalThis[kind](null); return null; } catch (error) { return error.name; } }, kind), "TypeError");
        await page.evaluate((kind) => {
          const a = document.getElementById("a"), b = document.getElementById("b");
          globalThis.nativeObserver = new globalThis[kind](() => {});
          for (const target of [a, b, a]) nativeObserver.observe(target, kind === "MutationObserver" ? { attributes: true } : {});
        }, kind);
        const counts = () => page.evaluate(() => __fullstackBrowserAudit.checkpoint().scopes.filter((s) => s.connected).map((s) => s.owned.subscriptions));
        assert.deepEqual(await counts(), [1, 1], kind);
        if (kind !== "MutationObserver") {
          await page.evaluate(() => nativeObserver.unobserve(document.getElementById("b")));
          assert.deepEqual(await counts(), [1, 0], kind);
          await page.evaluate(() => nativeObserver.unobserve(document.getElementById("a")));
          assert.deepEqual(await counts(), [0, 0], kind);
          await page.evaluate(() => nativeObserver.observe(document.getElementById("a")));
          assert.deepEqual(await counts(), [1, 0], kind);
        }
        await page.evaluate(() => nativeObserver.disconnect()); assert.deepEqual(await counts(), [0, 0], kind);
      }
      for (const mixed of [false, true]) {
        await page.evaluate((mixed) => new Promise((resolve) => {
          const a = document.getElementById("a"), b = document.getElementById("b");
          globalThis.nativeObserver = new MutationObserver(() => {
            globalThis.callbackTimer = setInterval(() => {}, 10000); resolve();
          });
          nativeObserver.observe(a, { attributes: true }); nativeObserver.observe(b, { attributes: true });
          a.setAttribute("data-probe", String(mixed));
          if (mixed) b.setAttribute("data-probe", String(mixed));
        }), mixed);
        const snapshot = await page.evaluate(() => __fullstackBrowserAudit.checkpoint());
        assert.deepEqual(snapshot.scopes.filter((s) => s.connected).map((s) => s.owned.timers), mixed ? [0, 0] : [1, 0]);
        assert.equal(snapshot.unattributed.timers, mixed ? 1 : 0);
        await page.evaluate(() => { clearInterval(callbackTimer); nativeObserver.disconnect(); });
      }
    } finally { await context.close(); }
  } finally { await browser.close(); }
});
