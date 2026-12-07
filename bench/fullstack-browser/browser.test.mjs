// Apparatus integration only. This minimal HTTP fixture is NOT a contender,
// renderer, oracle capture or claim of application/native-framework parity.
import test from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createHash, randomUUID } from "node:crypto";
import { chromium } from "@playwright/test";
import { launchNativeChromium } from "./run.mjs";
import { afterHotwireRenderFrame, dispatch, readStore, semanticSignature, waitForSemanticChange, readAstroAnnouncement, waitForAstroRoute, observedFrame } from "./journey.mjs";
import { inspectScopedBinding } from "./scopes.mjs";
import { nativeDOM, nativeForm, observeNetwork } from "./observe.mjs";
import { nuxtWriteEndpoint } from "./navigation.mjs";
import { performance } from "node:perf_hooks";
import { mutationProbes } from "./probes.mjs";
import { installResourceObserver, ResourceAudit } from "./resources.mjs";
import { marketplaceFixture } from "../fullstack/apps/nuxt/marketplace.fixture.mjs";

test("the native runner launches the same Chromium executable it records", { skip: process.platform !== "linux", timeout: 30000 }, async () => {
  const { browser, executable } = await launchNativeChromium(chromium);
  try {
    const page = await browser.newPage();
    await page.goto("data:text/html,<h1>Native renderer</h1>");
    assert.equal(await page.locator("h1").textContent(), "Native renderer");
    const cdp = await browser.newBrowserCDPSession();
    const { processInfo } = await cdp.send("SystemInfo.getProcessInfo");
    const identity = (path) => {
      const { dev, ino } = statSync(path, { bigint: true });
      return { dev, ino };
    };
    assert.equal(executable, chromium.executablePath());
    for (const type of ["browser", "renderer"]) {
      const process = processInfo.find((row) => row.type === type);
      assert.ok(Number.isSafeInteger(process?.id) && process.id > 0, `missing Chromium ${type} process`);
      assert.deepEqual(identity(`/proc/${process.id}/exe`), identity(executable), `${type} ran a different executable`);
    }
  } finally { await browser.close(); }
});

test("independent cookie readback and CSP-safe semantic observation", { timeout: 30000 }, async () => {
  const stores = new Map();
  const server = createServer(async (req, res) => {
    res.setHeader("content-security-policy", "default-src 'self'; script-src 'none'; form-action 'self'");
    const cookie = /session=([a-f0-9-]+)/.exec(req.headers.cookie ?? "")?.[1];
    if (req.url === "/api/alerts") {
      res.setHeader("content-type", "application/json"); res.end(JSON.stringify(stores.get(cookie) ?? [])); return;
    }
    if (req.method === "POST") {
      if (req.headers["sec-fetch-site"] === "cross-site" || req.headers.origin && req.headers.origin !== `http://${req.headers.host}`) { res.writeHead(403); res.end("Forbidden"); return; }
      if (req.url.endsWith("/item_missing")) { res.writeHead(req.headers["x-csrf-token"] === "SECRET-META" ? 404 : 422); res.end("Not found"); return; }
      let body = ""; for await (const p of req) body += p;
      const values = new URLSearchParams(body), id = cookie ?? randomUUID();
      const rows = stores.get(id) ?? [];
      if (values.get("email")?.includes("@") && values.get("target_price") === "1.25") rows.push({ item_id: "item_2", email: values.get("email"), target_minor: 125 });
      stores.set(id, rows); res.setHeader("set-cookie", `session=${id}; HttpOnly; SameSite=Lax; Path=/`);
    }
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><meta name="csrf-token" content="SECRET-META"><article class="marketplace"><h1>${req.method === "POST" ? "Submitted" : "Ready"}</h1><div class="marketplace__alert"><form method="post" action="/marketplace/en-US/item_1"><input name="email"><input name="target_price"><input type="hidden" name="csrf" value="SECRET"><button>Submit</button></form></div></article>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  const base = `http://127.0.0.1:${server.address().port}`;
  let browser;
  try {
    browser = await chromium.launch({ headless: true });
    const context = await browser.newContext({ javaScriptEnabled: false });
    const other = await browser.newContext({ javaScriptEnabled: false });
    const store = { path: "/api/alerts" };
    try {
      const page = await context.newPage(); await page.goto(base);
      assert.deepEqual((await readStore(base, store, context.request)).alerts, []);
      const submit = async (email, price) => {
        await page.locator('[name="email"]').fill(email); await page.locator('[name="target_price"]').fill(price);
        await page.getByRole("button", { name: "Submit" }).click();
      };
      await submit("browser@example.test", "1.25");
      const accepted = (await readStore(base, store, context.request)).alerts;
      assert.deepEqual(accepted, [{ item_id: "item_2", email: "browser@example.test", target_minor: 125 }]);
      assert.deepEqual((await readStore(base, store, other.request)).alerts, []);
      await submit("invalid-email", "1.25"); assert.deepEqual((await readStore(base, store, context.request)).alerts, accepted);
      await submit("browser@example.test", "0"); assert.deepEqual((await readStore(base, store, context.request)).alerts, accepted);
      const probes = await mutationProbes({ browser, context, page, base, profile: { key: "apparatus", steps: [{ kind: "accepted-write", input: { target_price: "1.25" } }, { itemId: "item_1" }] }, readback: store });
      assert.deepEqual(probes.failures, []); assert.deepEqual(probes.attempts.map((p) => p.status), [403, 403, 404]);
      assert.ok(probes.attempts.every((p) => JSON.stringify(p.readback.alerts) === JSON.stringify(accepted)));
      assert.ok(!JSON.stringify(probes).includes("SECRET"));
    } finally { await context.close(); await other.close(); }
    const csp = await browser.newContext({ javaScriptEnabled: true });
    try {
      const page = await csp.newPage(); await page.goto(base);
      const before = await page.evaluate(semanticSignature);
      await page.getByRole("button", { name: "Submit" }).click();
      await waitForSemanticChange(page, before);
      assert.match(await page.locator("h1").innerText(), /^Submitted$/);
    } finally { await csp.close(); }
  } finally {
    if (browser) await browser.close(); server.closeAllConnections(); await new Promise((r) => server.close(r));
  }
});

test("resource audit observes real retirement, leaked callbacks/timers, and destroyed realms", { timeout: 60000 }, async () => {
  const server = createServer((req, res) => {
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><header><a href="/">Away</a></header><article class="marketplace"><h1>Before</h1><button>Start</button></article><script>
      const root = document.querySelector('article'), button = root.querySelector('button'); let timer;
      const callback = () => { root.dataset.calls = String(Number(root.dataset.calls || 0) + 1); timer ??= setInterval(() => { root.dataset.tick = String(Date.now()); }, 30); };
      button.addEventListener('click', callback);
      const observer = new MutationObserver(() => {}); observer.observe(root, { attributes: true });
      ${req.url === "/opaque" ? "window.addEventListener('opaque-page-event', () => {});" : ""}
      document.querySelector('header a').addEventListener('click', event => { event.preventDefault();
        ${req.url !== "/leak" ? "button.removeEventListener('click', callback); clearInterval(timer); observer.disconnect();" : ""}
        root.remove(); document.body.append(document.createElement('main'));
      });
    </script>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  let browser;
  try {
    browser = await chromium.launch({ headless: true });
    for (const path of ["/clean", "/leak", "/opaque"]) {
      const context = await browser.newContext(); await context.addInitScript(installResourceObserver);
      try {
        const page = await context.newPage(), cdp = await context.newCDPSession(page);
        const audit = new ResourceAudit(page, cdp, true); await cdp.send("Runtime.enable");
        const baseline = await audit.checkpoint(); assert.ok(baseline.scopes.every((s) => Object.values(s.owned).every((n) => n === 0)));
        await page.goto(`http://127.0.0.1:${server.address().port}${path}`); await page.getByRole("button", { name: "Start" }).click();
        const before = await audit.checkpoint(); const owned = before.scopes.find((s) => s.scope === before.scope).owned;
        assert.equal(owned.listeners, 1); assert.equal(owned.timers, 1); assert.equal(owned.subscriptions, 1);
        const cleanup = await audit.cleanup({ timeoutMs: 15000, observationMs: 100, network: { rows: [], drain: async () => {} }, runtimeErrors: [] });
        if (path === "/clean") { assert.equal(cleanup.outcome, "observed", JSON.stringify(cleanup)); assert.equal(cleanup.probe.beforeSha256, cleanup.probe.afterSha256); }
        else if (path === "/leak") { assert.equal(cleanup.outcome, "failed"); assert.ok(cleanup.probe.owned.listeners > 0 && cleanup.probe.owned.timers > 0); assert.notEqual(cleanup.probe.beforeSha256, cleanup.probe.immediateSha256); }
        else { assert.equal(cleanup.outcome, "failed"); assert.ok(cleanup.after.unattributed.listeners > 0); assert.match(cleanup.failures.join(" "), /Unattributed native resources/); }
        await page.goto(`http://127.0.0.1:${server.address().port}/clean`);
        const previous = await audit.checkpoint(); await page.reload(); const next = await audit.checkpoint();
        const retired = audit.retired(previous, next);
        assert.equal(retired.owned, null); assert.equal(retired.probeAvailable, false); assert.ok(next.nativeContextEvents.length);
      } finally { await context.close(); }
    }
    const disabled = await browser.newContext({ javaScriptEnabled: false });
    try {
      await disabled.addInitScript(installResourceObserver); const page = await disabled.newPage(); const cdp = await disabled.newCDPSession(page);
      const audit = new ResourceAudit(page, cdp, false); await page.goto(`http://127.0.0.1:${server.address().port}/clean`);
      const snapshot = await audit.checkpoint(); assert.equal(snapshot.scriptExecutionEnabled, false);
      assert.ok(snapshot.scopes.every((s) => Object.values(s.owned).every((n) => n === 0)));
    } finally { await disabled.close(); }
  } finally { if (browser) await browser.close(); server.closeAllConnections(); await new Promise((r) => server.close(r)); }
});

test("Astro announcement cannot authorize dispatch after the deadline", { timeout: 5000 }, async () => {
  const { promise: reading, resolve: finishRead } = Promise.withResolvers();
  let read = false, dispatched = false;
  const page = { evaluate: () => { read = true; return reading; } };
  await assert.rejects(readAstroAnnouncement(page, performance.now() - 1), /before the action deadline/);
  assert.equal(read, false);
  const action = readAstroAnnouncement(page, performance.now() + 100).then(() => { dispatched = true; });
  assert.equal(read, true);
  await assert.rejects(action, /before the action deadline/);
  finishRead({ realm: "late", announcement: 1, settled: true });
  await reading;
  assert.equal(dispatched, false);
});

test("a submit that becomes actionable too late is not sent", { timeout: 10000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    await page.setContent('<div class="marketplace__alert"><form><input name="email"><input name="target_price"><button type="submit" disabled>Save</button></form></div>');
    await page.evaluate(() => {
      globalThis.submitted = 0;
      document.querySelector("form").addEventListener("submit", (e) => { e.preventDefault(); globalThis.submitted++; });
    });
    const lateEnable = new Promise((resolve) => setTimeout(resolve, 500))
      .then(() => page.locator("button").evaluate((button) => { button.disabled = false; }));
    try {
      await assert.rejects(dispatch(page, { kind: "accepted-write", input: { email: "a@example.test", target_price: "1" } },
        performance.now() + 250), /Timeout|action deadline/);
    } finally { await lateEnable; }
    assert.equal(await page.evaluate(() => globalThis.submitted), 0);
  } finally { await browser.close(); }
});

test("Astro route settling needs a fresh announcement and the end of the transition", { timeout: 15000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    await page.addInitScript(installResourceObserver);
    await page.goto("data:text/html,<div aria-live=assertive class=astro-route-announcer>Previous</div>");
    const prior = await readAstroAnnouncement(page, performance.now() + 5000);
    assert.equal(prior.settled, true);
    assert.equal(typeof prior.announcement, "number");
    const samples = [];
    const controlled = {
      async evaluate(fn) {
        const sample = await page.evaluate(fn);
        samples.push(sample.settled && sample.announcement !== prior.announcement);
        if (samples.length === 1) await page.evaluate(() => {
          const old = document.querySelector(".astro-route-announcer");
          const next = old.cloneNode(false);
          old.replaceWith(next);
          document.documentElement.setAttribute("data-astro-transition", "forward");
        });
        if (samples.length === 2) await page.locator(".astro-route-announcer").evaluate((node) => { node.textContent = "Next"; });
        if (samples.length === 3) await page.evaluate(() => document.documentElement.removeAttribute("data-astro-transition"));
        return sample;
      },
    };
    await waitForAstroRoute(controlled, prior, performance.now() + 5000);
    assert.deepEqual(samples, [false, false, false, true]);
    await assert.rejects(waitForAstroRoute(page, prior, performance.now() - 1), /within the action deadline/);
    await assert.rejects(waitForAstroRoute({ evaluate: () => new Promise(() => {}) }, prior, performance.now() + 25),
      /within the action deadline/);
    await page.addStyleTag({ content: "::view-transition-old(root), ::view-transition-new(root) { animation-duration: 30s; }" });
    await page.evaluate(() => {
      const transition = document.startViewTransition(() => { document.body.dataset.updated = ""; });
      globalThis.finishNativeTransition = async () => { transition.skipTransition(); await transition.finished; };
      return transition.ready;
    });
    const nativeSamples = [];
    await waitForAstroRoute({
      async evaluate(fn) {
        const sample = await page.evaluate(fn);
        nativeSamples.push(sample.settled);
        if (nativeSamples.length === 1) await page.evaluate(() => globalThis.finishNativeTransition());
        return sample;
      },
    }, prior, performance.now() + 5000);
    assert.deepEqual(nativeSamples, [false, true]);
    let reads = 0;
    await waitForAstroRoute({
      async evaluate(fn) {
        if (++reads === 1) {
          await page.goto("data:text/html,<h1>Replacement document</h1>");
          throw new Error("Cannot find context with specified id");
        }
        return page.evaluate(fn);
      },
    }, prior, performance.now() + 5000);
    assert.equal(reads, 2);
    assert.notEqual((await readAstroAnnouncement(page, performance.now() + 5000)).realm, prior.realm);
  } finally { await browser.close(); }
});

test("Astro route observations do not attribute temporarily moved native resources", { timeout: 15000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    const cdp = await page.context().newCDPSession(page);
    const audit = new ResourceAudit(page, cdp, true);
    await page.setContent('<article class="marketplace"></article><button>Site action</button><div aria-live="assertive" class="astro-route-announcer">Marketplace</div>');
    await page.evaluate(installResourceObserver);
    await page.evaluate(() => {
      const button = document.querySelector("button");
      button.addEventListener("site", () => {});
      document.querySelector("article").append(button);
    });
    const { realm, announcement, settled } = await readAstroAnnouncement(page, performance.now() + 5000);
    assert.equal(typeof announcement, "number");
    assert.equal(settled, true);
    await page.evaluate(() => document.body.append(document.querySelector("button")));
    const snapshot = await audit.checkpoint();
    assert.equal(realm, snapshot.realm);
    assert.equal(snapshot.unattributed.listeners, 1);
    assert.equal(snapshot.scopes.find((s) => s.scope === snapshot.scope).owned.listeners, 0);
  } finally { await browser.close(); }
});

test("reading the Astro announcement does not retain the replaced body", { timeout: 15000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    for (const strongControl of [true, false]) {
      const page = await browser.newPage();
      try {
        await page.addInitScript(installResourceObserver);
        await page.goto("data:text/html,<article class=marketplace><button>Original</button></article><div aria-live=assertive class=astro-route-announcer>Old</div>");
        const cdp = await page.context().newCDPSession(page);
        const audit = new ResourceAudit(page, cdp, true);
        await page.evaluate(() => document.querySelector("button").addEventListener("click", () => {}));
        const original = await audit.checkpoint();
        assert.equal(original.scopes.find((row) => row.scope === original.scope).owned.listeners, 1);
        const prior = strongControl ? await page.evaluateHandle(() => document.querySelector(".astro-route-announcer"))
          : await readAstroAnnouncement(page, performance.now() + 5000);
        try {
          await page.evaluate(() => {
            const body = document.createElement("body");
            body.innerHTML = '<article class="marketplace">New</article>';
            document.body.replaceWith(body);
          });
          await cdp.send("HeapProfiler.collectGarbage");
          await cdp.send("HeapProfiler.collectGarbage");
          assert.equal(audit.retired(original, await audit.checkpoint())?.owned?.listeners, strongControl ? 1 : 0);
        } finally { if (strongControl) await prior.dispose(); }
      } finally { await page.close(); }
    }
  } finally { await browser.close(); }
});

test("Hotwire waits one real frame for the pinned render site without adopting a changed scope", async () => {
  const pending = { realm: "realm", scope: "scope", document: { path: "/marketplace/en-US/item_1" }, at: performance.now(),
    unattributed: { timers: 1 }, unattributedDetails: [{ kind: "timers", source: ["at test", "at a (/assets/turbo.min-9fd88cd5.js:5:2670)"] }] };
  const noTimer = { ...pending, unattributed: { timers: 0 }, unattributedDetails: [] };
  const foreign = { ...pending, unattributedDetails: [{ kind: "timers", source: ["at test", "at a (/assets/foreign.js:5:2670)"] }] };
  let frames = 0, reads = 0;
  const page = { async evaluate() { frames++; } };
  const resources = { async checkpoint() { reads++; return { ...noTimer, at: performance.now() }; } };
  assert.equal(await afterHotwireRenderFrame(page, resources, foreign, performance.now() + 5000), foreign);
  assert.equal(await afterHotwireRenderFrame(page, resources, noTimer, performance.now() + 5000), noTimer);
  assert.deepEqual([frames, reads], [0, 0]);
  assert.equal((await afterHotwireRenderFrame(page, resources, pending, performance.now() + 5000)).unattributed.timers, 0);
  assert.deepEqual([frames, reads], [1, 1]);
  await assert.rejects(afterHotwireRenderFrame(page, { async checkpoint() { return { ...noTimer, scope: "new" }; } }, pending,
    performance.now() + 5000), /Hotwire render scope changed/);
  await assert.rejects(afterHotwireRenderFrame(page, resources, pending, performance.now() - 1), /exceeded the action deadline/);
});

test("Hotwire waits for pinned progress timers to clear, but never waits out another timer", async () => {
  const timer = (site) => ({ kind: "timers", source: ["at test", `at progress (/assets/turbo.min-9fd88cd5.js:19:${site})`] });
  const sample = (...sites) => ({ realm: "realm", scope: "scope", document: { path: "/marketplace/en-US/item_1" }, at: performance.now(),
    unattributed: { timers: sites.length }, unattributedDetails: sites.map(timer) });
  const page = { async evaluate() {} }, first = sample(1085, 859), released = sample(), unknown = sample(1288, 1289);
  const snapshots = [sample(1288), released];
  const resources = { async checkpoint() { assert.ok(snapshots.length); return snapshots.shift(); } };
  assert.equal(await afterHotwireRenderFrame(page, resources, first, performance.now() + 1000), released);
  assert.equal(snapshots.length, 0);
  assert.equal(await afterHotwireRenderFrame(page, resources, unknown, performance.now() + 1000), unknown);
});

test("CDP reads TanStack's mounted lexical binding without submitting or saving scope contents", { timeout: 30000 }, async () => {
  const server = createServer((req, res) => {
    res.setHeader("content-type", "text/html");
    res.end('<!doctype html><div class="marketplace__alert"><form></form></div>');
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  const base = `http://127.0.0.1:${server.address().port}`;
  let browser;
  try {
    browser = await chromium.launch({ headless: true }); const context = await browser.newContext();
    try {
      const page = await context.newPage(); await page.goto(base);
      await observedFrame(page, performance.now() + 5000);
      const cdp = await context.newCDPSession(page); const released = [];
      const audited = { send: async (method, args) => { if (method === "Runtime.releaseObjectGroup") released.push(args.objectGroup); return cdp.send(method, args); } };
      await page.evaluate(() => {
        globalThis.submissions = 0;
        const form = document.querySelector("form");
        const secret = "SECRET-NOT-A-RECEIPT";
        const server = Object.assign(() => { globalThis.submissions++; return secret; }, { url: "/_serverFn/" + "b".repeat(64) });
        const nativeSubmit = (event) => server({ data: event });
        form.__reactProps$apparatus = { onSubmit: (event) => nativeSubmit(event) };
      });
      const tanstack = await inspectScopedBinding(audited, "tanstack-start", base, "/marketplace/fr-FR/item_2");
      assert.equal(tanstack.binding.path, "/_serverFn/" + "b".repeat(64));
      assert.equal(await page.evaluate(() => globalThis.submissions), 0);
      assert.ok(!JSON.stringify(tanstack).includes("SECRET")); assert.equal(released.length, 1);
      await page.evaluate(() => { document.querySelector("form").remove(); });
      assert.equal((await inspectScopedBinding(audited, "tanstack-start", base, "/marketplace/fr-FR/item_2")).binding, null);
      assert.equal(released.length, 2);
    } finally { await context.close(); }
  } finally { if (browser) await browser.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
});

test("Chromium refuses unproved Nuxt native submit lookalikes without dispatch", { timeout: 30000 }, async () => {
  const action = "/marketplace/fr-FR/item_2";
  let posts = 0;
  const server = createServer((req, res) => {
    if (req.method === "POST") posts++;
    res.setHeader("content-type", "text/html");
    res.end(`<!doctype html><article class="marketplace"><section class="marketplace__alert">
      <form method="post" action="${action}"><button>Submit</button></form>
      </section><form id="other" method="post" action="${action}"></form></article>`);
  });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  const base = `http://127.0.0.1:${server.address().port}`;
  let browser;
  try {
    browser = await chromium.launch({ headless: true });
    for (const audited of [true, false]) {
      const context = await browser.newContext();
      try {
        if (audited) await context.addInitScript(installResourceObserver);
        const page = await context.newPage(), cdp = await context.newCDPSession(page);
        await page.goto(base + action);
        const mount = (mode) => page.evaluate((mode) => {
          const mounted = document.querySelector(".marketplace__alert form"), other = document.querySelector("#other");
          const form = mode === "foreign" ? other : mounted;
          const target = mode === "other" ? other : mounted;
          const route = { params: { id: mode === "wrong-path" ? "item_1" : "item_2", locale: "fr-FR" } };
          const lifetime = new AbortController(), request = fetch;
          async function privateScopeCanary(element, signal) {
            document.body.dataset.called = "PRIVATE-CALLBACK-TEXT";
            const body = new FormData(element);
            return request(`/api/marketplace/${encodeURIComponent(String(route.params.id))}`, { method: "POST", body, signal });
          }
          const helper = mode === "shadowed" ? (element, request) => {
            void route; return request("/api/marketplace/item_2", { method: "POST" });
          } : mode === "uncalled" ? () => {
            const neverCalled = () => request("/api/marketplace/item_2", { method: "POST" }); void neverCalled;
          } : mode === "two-posts" ? async () => {
            await request("/api/marketplace/item_2", { method: "POST" });
            await request("/api/marketplace/item_1", { method: "POST" });
          } : mode === "dead-post" ? () => {
            if (false) request("/api/marketplace/item_2", { method: "POST" });
          } : mode === "noop" ? (() => {
            const noop = () => {};
            return () => noop("/api/marketplace/item_2", { method: "POST" });
          })() : privateScopeCanary;
          const handler = mode === "dead-listener" ? (event) => {
            if (false) { event.preventDefault(); void helper(form, lifetime.signal); }
          } : mode === "minified" ? e => (e.preventDefault(), void helper(form, lifetime.signal)) : (event) => {
            event.preventDefault();
            void helper(form, lifetime.signal);
          };
          if (mode === "probe") mounted[Symbol("_vei")] = { onSubmit: { value: handler } };
          else target.addEventListener("submit", handler, { signal: lifetime.signal });
          if (mode === "competing") target.addEventListener("submit", () => {});
          if (mode === "two-forms") mounted.after(other);
          if (mode === "aborted") lifetime.abort();
        }, mode);
        const read = async (js = true) => nativeForm(page, await page.evaluate(nativeDOM), "nuxt", js, cdp);
        for (const mode of ["mounted", "minified", "absent", "probe", "other", "foreign", "competing", "two-forms",
          "wrong-path", "shadowed", "uncalled", "two-posts", "dead-post", "noop", "dead-listener", "aborted"]) {
          await page.reload();
          if (mode !== "absent") await mount(mode);
          const form = await read();
          assert.equal(form.action, action);
          assert.equal(form.enhancement, null, `${mode}, audited=${audited}`);
          const fallback = await read(false);
          assert.equal(fallback.method, "POST");
          assert.equal(fallback.action, action);
          assert.equal(fallback.enhancement, undefined);
          assert.doesNotMatch(JSON.stringify(form), /PRIVATE-CALLBACK-TEXT|privateScopeCanary/);
          assert.equal(await page.locator("body").getAttribute("data-called"), null);
        }
      } finally { await context.close(); }
    }
    assert.equal(posts, 0);
    const fallback = await browser.newContext({ javaScriptEnabled: false });
    try {
      const page = await fallback.newPage(); await page.goto(base + action);
      const form = await nativeForm(page, await page.evaluate(nativeDOM), "nuxt", false, null);
      assert.equal(form.action, action); assert.equal(form.enhancement, undefined);
      const sent = page.waitForRequest((req) => req.method() === "POST");
      await page.getByRole("button", { name: "Submit" }).click();
      assert.equal((await sent).url(), base + action); assert.equal(posts, 1);
    } finally { await fallback.close(); }
  } finally { if (browser) await browser.close(); server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); }
});

test("pinned Nuxt 4.6.4 production form binds before its real fetch and independent readback",
  { timeout: 30_000, skip: process.env.BROWSER_NUXT_PRODUCTION !== "1" }, async (t) => {
    const app = new URL("../fullstack/apps/nuxt/", import.meta.url);
    const manifest = (path) => JSON.parse(readFileSync(new URL(path, app), "utf8"));
    for (const version of [manifest("package.json").dependencies.nuxt,
      manifest("package-lock.json").packages["node_modules/nuxt"].version, manifest("node_modules/nuxt/package.json").version]) {
      assert.equal(version, "4.6.4");
    }
    const fixtureDir = mkdtempSync(join(tmpdir(), "corten-nuxt-listener-")), fixture = join(fixtureDir, "marketplace.json");
    t.after(() => rmSync(fixtureDir, { recursive: true, force: true }));
    writeFileSync(fixture, JSON.stringify(marketplaceFixture()));
    const server = spawn(process.execPath, [".output/server/index.mjs"], {
      cwd: fileURLToPath(app), windowsHide: true, stdio: ["ignore", "pipe", "pipe"],
      env: { ...process.env, NODE_ENV: "production", NITRO_HOST: "127.0.0.1", NITRO_PORT: "0", NITRO_UNIX_SOCKET: "",
        MARKETPLACE_SOURCE: "fixture", MARKETPLACE_FIXTURE_PATH: fixture },
    });
    const closed = once(server, "close");
    server.stderr.resume();
    let browser, startupDeadline;
    try {
      const base = await Promise.race([new Promise((resolve) => {
        let prefix = "";
        server.stdout.on("data", (chunk) => {
          prefix = (prefix + chunk).slice(-1024);
          const url = /Listening on (http:\/\/127\.0\.0\.1:\d+)\s/.exec(prefix)?.[1];
          if (url) resolve(url);
        });
      }), new Promise((_, reject) => {
        startupDeadline = setTimeout(() => reject(new Error("Pinned Nuxt production server did not listen within 5 seconds")), 5000);
      }), closed.then(() => { throw new Error("Pinned Nuxt production server exited before listening"); })]);
      clearTimeout(startupDeadline);
      browser = await chromium.launch();
      const context = await browser.newContext();
      await context.addInitScript(installResourceObserver);
      const page = await context.newPage(), cdp = await context.newCDPSession(page);
      const action = "/marketplace/fr-FR/item_1", path = "/api/marketplace/item_1";
      const network = observeNetwork(page), posts = () => network.rows.filter((request) => request.method === "POST");
      assert.equal((await page.goto(base + action)).status(), 200);
      await page.waitForFunction(() => window.__hydratedAt !== undefined, undefined, { timeout: 5000 });
      const read = async (protocol = cdp) => nativeForm(page, await page.evaluate(nativeDOM), "nuxt", true, protocol);
      await page.evaluate(() => { globalThis.originalFixtureFetch = globalThis.fetch; globalThis.fetch = () => {}; });
      const changed = await read();
      assert.equal(changed.enhancement, null);
      assert.equal(changed.bindingObservation.trace.length, 1, "the authentic listener was found, but its request bridge changed");
      await page.evaluate(() => { globalThis.fetch = globalThis.originalFixtureFetch; delete globalThis.originalFixtureFetch; });
      let changedInventory = false;
      const raced = await read({ send: async (method, args) => {
        const result = await cdp.send(method, args);
        if (!changedInventory && method === "DOMDebugger.getEventListeners") {
          changedInventory = true;
          await page.evaluate(() => {
            const lifetime = new AbortController();
            document.querySelector(".marketplace__alert form").addEventListener("submit", () => {}, { signal: lifetime.signal });
            globalThis.removeCompetitor = () => { lifetime.abort(); delete globalThis.removeCompetitor; };
          });
        }
        return result;
      } });
      assert.equal(raced.enhancement, null);
      assert.ok(changedInventory && raced.bindingObservation.trace.length === 2);
      await page.evaluate(() => globalThis.removeCompetitor());
      await page.evaluate(() => {
        const mounted = document.querySelector(".marketplace__alert form");
        const foreign = mounted.cloneNode(true);
        mounted.replaceWith(foreign);
        document.body.append(mounted);
        globalThis.restoreMounted = () => { foreign.replaceWith(mounted); delete globalThis.restoreMounted; };
      });
      assert.equal((await read()).enhancement, null, "the old listener is still attached, but not to the current form");
      await page.evaluate(() => globalThis.restoreMounted());
      const form = await read();
      assert.equal(form.enhancement?.path, path, JSON.stringify(form.bindingObservation));
      assert.deepEqual(posts(), []);
      assert.deepEqual((await readStore(base, { path: "/api/alerts" }, context.request)).alerts, []);
      await page.locator(".marketplace__alert [name=email]").fill("browser@example.test");
      await page.locator(".marketplace__alert [name=target_price]").fill("1,25");
      const finished = page.waitForEvent("requestfinished", (request) => request.method() === "POST");
      await page.locator(".marketplace__alert button[type=submit]").click();
      assert.equal((await (await finished).response()).status(), 200);
      await network.drain();
      const [post] = posts();
      assert.equal(posts().length, 1);
      assert.equal(nuxtWriteEndpoint(form, post, action), path);
      assert.equal(nuxtWriteEndpoint({ ...form, enhancement: { path, transport: "fetch" } }, post, action), null);
      assert.equal(nuxtWriteEndpoint({ ...form, bindingObservation: { ...form.bindingObservation, trace: [] } }, post, action), null);
      for (const [field, wrong] of [
        ["rawFunctionSha256", "3996b6920e849bc296ff1239ed97a7cfbad8f4dd04323637e7454e3776c6185b"],
        ["forwardFunctionSha256", "d7619ff16a9e4ee77462d1541f223a5311c7dda3ea3ac247c827a263136d074b"],
        ["forwardFunctionSha256", "0".repeat(64)],
      ]) assert.equal(nuxtWriteEndpoint({ ...form, enhancement: { ...form.enhancement, [field]: wrong } }, post, action), null);
      assert.equal(nuxtWriteEndpoint(form, { ...post, path: "/api/marketplace/item_2" }, action), null);
      assert.equal(nuxtWriteEndpoint(form, { ...post, resource: "document" }, action), null);
      for (const url of [`${base}${path}?hidden=fixture`, `http://localhost${path}`]) {
        assert.equal(nuxtWriteEndpoint(form, { ...post, urlSha256: createHash("sha256").update(url).digest("hex") }, action), null);
      }
      assert.deepEqual((await readStore(base, { path: "/api/alerts" }, context.request)).alerts,
        [{ item_id: "item_1", email: "browser@example.test", target_minor: 125 }]);
    } finally {
      clearTimeout(startupDeadline);
      try { if (browser) await browser.close(); }
      finally { server.kill(); await closed; }
    }
  });
