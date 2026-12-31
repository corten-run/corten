// Browser smoke test of the production pieces, against the card-market example (API or fixture mode).
// Usage: node examples/card-market/smoke.mjs [http://localhost:18410]
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium, firefox, webkit } from "@playwright/test";
import { quiet, retrying, steady } from "../../scripts/lib/steady.mjs";
import { stall } from "../../scripts/lib/stall.mjs";
import { liveRegion } from "../../scripts/smoke/live-region.mjs";
import { mcpAppBridge, mcpAppView, startHost } from "../../scripts/smoke/mcp-apps.mjs";

const base = process.argv[2] ?? "http://localhost:18410";
const failures = [];
const seen = stall(5);
const check = (name, ok, detail = "") => {
  seen(name);
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? ` (${detail})` : ""}`);
  if (!ok) failures.push(name);
};
/** A check this browser cannot make, and why. */
const skip = (/** @type {string} */ name, /** @type {string} */ why) => {
  seen(name);
  console.log(`skip ${name} (${why})`);
};

const browser = steady(await chromium.launch({ headless: true }));
try {
  const context = await browser.newContext();
  const page = await context.newPage();
  const errors = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(e.message));

  await page.goto(`${base}/`);
  await page.waitForFunction(() => typeof (/** @type {any} */ (window)).__hydratedAt === "number");
  await page.evaluate(() => ((/** @type {any} */ (window)).__marker = 1));

  // Hover first so the runtime prefetches, then click.
  let prefetches = 0;
  page.on("request", (r) => r.headers()["corten"] === "nav" && r.url().endsWith("/items/item_5") && (prefetches += 1));
  await page.hover('a[href="/items/item_5"]');
  await page.waitForTimeout(300);
  await page.click('a[href="/items/item_5"]');
  await page.waitForFunction(() => document.querySelector("h1")?.textContent === "Card Name 5");
  check("client navigation keeps the page", await page.evaluate(() => (/** @type {any} */ (window)).__marker === 1));
  check("hover prefetch is reused by the click", prefetches === 1, `${prefetches} nav request(s)`);
  check("title follows navigation", (await page.title()) === "Card Name 5 | Card Market");
  check(
    "head tags follow navigation",
    (await page.$$eval('head [data-corten-head][rel="canonical"]', (l) => l.map((x) => x.getAttribute("href")))).join() === "/items/item_5",
  );
  const scripts = await page.evaluate(() =>
    performance.getEntriesByType("resource").map((e) => e.name).filter((n) => /\/scripts\/listing_sort\.js$/.test(n)),
  );
  check("the scripts a navigation's markup names load from versioned URLs", scripts.length === 1 && scripts.every((n) => /\/assets\/[0-9a-f]{12}\/scripts\//.test(n)), scripts.join(" "));

  // Styles: tokens, a component's scoped rules and a responsive utility, from components.css.
  const styles = await page.evaluate(() => {
    const css = (/** @type {string} */ selector) => getComputedStyle(/** @type {Element} */ (document.querySelector(selector)));
    const root = document.documentElement;
    const ink = () => getComputedStyle(root).getPropertyValue("--color-ink").trim();
    const light = ink();
    root.dataset.theme = "dark";
    const dark = ink();
    delete root.dataset.theme;
    // A context on an element inside the page applies there, and a compact density's spacing too.
    const panel = document.createElement("section");
    panel.dataset.theme = "dark";
    panel.dataset.density = "compact";
    document.body.append(panel);
    const inner = getComputedStyle(panel);
    const scoped = [inner.getPropertyValue("--color-ink").trim(), inner.getPropertyValue("--space-4").trim()];
    // A light part inside the dark panel is light again, controls included.
    const nested = document.createElement("div");
    nested.dataset.theme = "light";
    panel.append(nested);
    const deeper = getComputedStyle(nested);
    scoped.push(deeper.getPropertyValue("--color-ink").trim(), deeper.colorScheme);
    panel.remove();
    return {
      accent: getComputedStyle(root).getPropertyValue("--color-accent").trim(),
      price: css("[data-scope=listing-sort] tbody td:last-child").fontVariantNumeric,
      themes: [light, dark],
      scoped,
    };
  });
  check("design tokens are custom properties", styles.accent === "#6b3fd4", styles.accent);
  check("a component's scoped stylesheet applies", styles.price === "tabular-nums", styles.price);
  // The item page's top: on a desktop the picture beside the title and the price; on a phone one
  // column, title, picture, price. The price's row is spaced by a responsive utility: the
  // --space-5 token on a desktop, --space-3 on a phone.
  const top = () =>
    page.evaluate(() => {
      const box = (/** @type {string} */ s) => /** @type {Element} */ (document.querySelector(s)).getBoundingClientRect();
      const [title, gallery, price] = [box("article h1"), box("article > div > div:nth-child(2)"), box("article > div > section")];
      const probe = document.body.appendChild(document.createElement("div"));
      const token = (/** @type {string} */ name) => ((probe.style.columnGap = `var(${name})`), getComputedStyle(probe).columnGap);
      const space = { 3: token("--space-3"), 5: token("--space-5") };
      probe.remove();
      return {
        beside: gallery.right <= title.left && gallery.right <= price.left && price.top < gallery.bottom,
        stacked: title.bottom <= gallery.top && gallery.bottom <= price.top,
        gap: getComputedStyle(/** @type {Element} */ (document.querySelector("article > div > section"))).columnGap,
        space,
      };
    });
  await page.setViewportSize({ width: 1280, height: 720 });
  const wide = await top();
  await page.setViewportSize({ width: 390, height: 844 });
  const phone = await top();
  await page.setViewportSize({ width: 1280, height: 720 });
  check("the item's picture sits beside its title and price on a desktop, above the price on a phone", wide.beside && phone.stacked, JSON.stringify({ wide, phone }));
  check(
    "a responsive utility spaces the price's row by the width's token",
    wide.space[5] !== wide.space[3] && wide.gap === wide.space[5] && phone.gap === phone.space[3],
    JSON.stringify({ wide: [wide.gap, wide.space], phone: [phone.gap, phone.space] }),
  );
  check("a theme overrides tokens", styles.themes[0] === "#1d1b26" && styles.themes[1] === "#ecebf2", styles.themes.join(" "));
  check(
    "a theme and a density set on an element apply inside it, and a light part inside a dark one is light",
    styles.scoped.join(" ") === "#ecebf2 12px #1d1b26 light",
    styles.scoped.join(" "),
  );
  // The system's dark mode applies when the page chose no theme, and a page's own choice wins.
  await page.emulateMedia({ colorScheme: "dark" });
  const system = await page.evaluate(() => {
    const root = document.documentElement;
    const ink = () => getComputedStyle(root).getPropertyValue("--color-ink").trim();
    const scheme = () => getComputedStyle(root).colorScheme;
    const chose = [ink(), scheme()];
    // A light panel on the dark page: the default context declares its values, so it is light.
    const panel = document.createElement("section");
    panel.dataset.theme = "light";
    document.body.append(panel);
    const inner = [getComputedStyle(panel).getPropertyValue("--color-ink").trim(), getComputedStyle(panel).colorScheme];
    panel.remove();
    root.dataset.theme = "light";
    const light = [ink(), scheme()];
    delete root.dataset.theme;
    return { chose, light, inner };
  });
  await page.emulateMedia({ colorScheme: null });
  check(
    "a dark system makes a page that chose no theme dark, and data-theme=light keeps the page or a panel in it light",
    system.chose.join(" ") === "#ecebf2 light dark" && system.light.join(" ") === "#1d1b26 light" && system.inner.join(" ") === "#1d1b26 light",
    JSON.stringify(system),
  );

  const firstPrice = () => page.textContent("[data-scope=listing-sort] tbody tr:first-child td:last-child");
  const rowOrder = () => page.$$eval("[data-scope=listing-sort] tbody tr", (rows) => rows.map((r) => r.textContent).join("|"));
  const sort = "[data-scope=listing-sort] > button";
  const before = await firstPrice();
  const order = await rowOrder();
  await page.click(sort);
  check("a click runs the listing sort handler", (await firstPrice()) !== before && (await page.innerText(sort)) === "Price: high to low");
  await page.click(sort);
  check(
    "a second click restores the server's order, rows with the same price included",
    (await firstPrice()) === before && (await rowOrder()) === order && (await page.innerText(sort)) === "Price: low to high",
  );
  const more = await page.$("#show-all button");
  if (more) {
    const rows = await page.$$eval("#offer-rows tr", (r) => r.length);
    const want = Number(/\d+/.exec(await more.innerText())?.[0]);
    await more.click();
    await page.waitForSelector("#show-all", { state: "detached", timeout: 5000 }).catch(() => {});
    const after = await page.$$eval("#offer-rows tr", (r) => r.length);
    check("Show all adds the rest of the offers as a patch", rows === 5 && after === want && new URL(page.url()).search === "", `${rows} then ${after} of ${want}, at ${page.url()}`);
  }

  await page.fill('input[name="email"]', "buyer@example.com");
  await page.fill('input[name="target_price"]', "abc");
  await page.click('form[data-patch] button[type="submit"]');
  await page.waitForSelector("#alert-form-target_price-error", { timeout: 5000 }).catch(() => {});
  check("an invalid field shows its error from the server", ((await page.textContent("#alert-form-target_price-error").catch(() => "")) ?? "").includes("above zero"));
  check("focus moves to the invalid field", await page.evaluate(() => document.activeElement?.getAttribute("name") === "target_price"));
  check("valid input survives the error patch", (await page.inputValue('input[name="email"]')) === "buyer@example.com");
  await page.fill('input[name="target_price"]', "4.5");
  const { stayed: alertRegionStayed } = await liveRegion(page, "alert-message");
  await page.click('form[data-patch] button[type="submit"]');
  await page.waitForFunction(() => /Alert set/.test(document.getElementById("alert-message")?.textContent ?? ""));
  check("form action patches the message", await page.evaluate(() => (/** @type {any} */ (window)).__marker === 1));
  check("the price-alert patch keeps the live region and replaces its message", await alertRegionStayed());

  const registration = await page.evaluate(async () => {
    const reg = await navigator.serviceWorker.ready;
    return reg.active?.scriptURL ?? null;
  });
  check("service worker is registered and active", registration === `${base}/service-worker.js`);
  const manifest = await page.evaluate(async () => (await fetch("/manifest.webmanifest")).json());
  check("manifest is installable (name, 192 and 512 icons)", manifest.name === "Card Market" && manifest.icons.some((i) => i.sizes === "512x512"));
  // The browser reads every member the app sets (categories, screenshots, a shortcut) without an
  // error, and the images they name are served. (The smoke's catalog has no categories, so the
  // shortcut's page is checked to be the category page; a unit test checks the demo catalog has
  // items in it.)
  const manifestCdp = await context.newCDPSession(page);
  const read = await manifestCdp.send("Page.getAppManifest");
  check("the browser reads the manifest without errors", read.errors.length === 0, JSON.stringify(read.errors));
  const images = [...manifest.screenshots.map((s) => s.src), ...manifest.shortcuts.flatMap((s) => s.icons.map((i) => i.src))];
  const served = await page.evaluate(async (urls) => Promise.all(urls.map(async (u) => (await fetch(u)).status)), images);
  check("the manifest's screenshots and shortcut icon are served", images.length === 3 && served.every((s) => s === 200), JSON.stringify(served));
  // Each screenshot is the size the manifest says, or Chrome leaves it out of its install dialog.
  const sizes = await page.evaluate(async (shots) => Promise.all(shots.map(async (s) => {
    const img = new Image();
    img.src = s.src;
    try {
      await img.decode();
    } catch (error) {
      return [s.sizes, String(error)];
    }
    return [s.sizes, `${img.naturalWidth}x${img.naturalHeight}`];
  })), manifest.screenshots);
  check("each screenshot is the size the manifest says", sizes.length === 2 && sizes.every(([said, is]) => said === is), JSON.stringify(sizes));
  const shortcut = await page.evaluate(async (url) => {
    const r = await fetch(url);
    return { status: r.status, type: r.headers.get("content-type") ?? "", title: /<title>([^<]*)/.exec(await r.text())?.[1] ?? "" };
  }, manifest.shortcuts[0]?.url ?? "/none");
  check("a shortcut opens a page of the app", shortcut.status === 200 && shortcut.type.startsWith("text/html") && /ember.reach/i.test(shortcut.title), JSON.stringify(shortcut));
  await manifestCdp.detach();

  // Push: the app's worker script (Pwa::import_script) handles a push sent through DevTools, in
  // full Chromium (channel "chromium"): the headless shell denies notifications however they are
  // granted, so its worker's showNotification fails. The app's message, and one of another shape
  // (no title, a url that is not text) shown untitled with / passed to showNotification (#1039).
  const full = await chromium.launch({ headless: true, channel: "chromium" });
  try {
    const pushContext = await full.newContext();
    await pushContext.grantPermissions(["notifications"], { origin: base });
    const pushPage = await pushContext.newPage();
    await pushPage.goto(base + "/");
    const scriptURL = `${base}/service-worker.js`;
    await pushPage.waitForFunction((url) => {
      const worker = navigator.serviceWorker.controller;
      return Notification.permission === "granted" && worker?.state === "activated" && worker.scriptURL === url;
    }, scriptURL, { timeout: 10000 });

    // A timeout bounds the whole operation, not just the wait between DevTools calls.
    const withinFiveSeconds = async (run) => {
      const deadline = performance.now() + 5000;
      let timer;
      try {
        const result = await Promise.race([
          new Promise((resolve) => (timer = setTimeout(() => resolve(null), 5000))),
          run(),
        ]);
        return performance.now() < deadline ? result : null;
      } finally {
        clearTimeout(timer);
      }
    };

    const setUp = async (step, run) => {
      const result = await withinFiveSeconds(run);
      if (result === null) throw new Error(`Push setup: ${step} did not finish within five seconds`);
      return result;
    };

    const cdp = await setUp("newCDPSession", () => pushContext.newCDPSession(pushPage));
    const { targetInfo } = await setUp("Target.getTargetInfo", () => cdp.send("Target.getTargetInfo"));
    const ready = Promise.withResolvers();
    const onVersion = ({ versions }) => {
      const controlling = versions.find((v) => v.status === "activated" && v.scriptURL === scriptURL &&
        v.controlledClients?.includes(targetInfo.targetId));
      if (controlling) ready.resolve(controlling.registrationId);
    };
    cdp.on("ServiceWorker.workerVersionUpdated", onVersion);
    let registrationId;
    try {
      await setUp("ServiceWorker.enable", () => cdp.send("ServiceWorker.enable"));
      registrationId = await setUp("controlling worker lookup", () => ready.promise);
    } finally {
      cdp.off("ServiceWorker.workerVersionUpdated", onVersion);
    }

    // Chromium's display event reports the title and body, but does not guarantee the
    // notification is listable. A getNotifications() read can delete an unlisted row. Instead,
    // check the destination passed to showNotification and the push's waitUntil promises.
    const isPushWorker = (worker) => worker.url() === scriptURL;
    const worker = await setUp("worker discovery", async () => pushContext.serviceWorkers().find(isPushWorker) ??
      pushContext.waitForEvent("serviceworker", { predicate: isPushWorker, timeout: 0 }));
    const readNotification = await setUp("observer installation", () => worker.evaluateHandle(() => {
      const results = new Map();
      const resultFor = (body) => {
        if (!results.has(body)) results.set(body, Promise.withResolvers());
        return results.get(body);
      };
      const lifetimes = new Map();
      const waitUntil = ExtendableEvent.prototype.waitUntil;
      ExtendableEvent.prototype.waitUntil = function (promise) {
        waitUntil.call(this, promise);
        if (!(this instanceof PushEvent)) return;
        // Correlate by the payload's body, so this covers pushes with a JSON body, as both sends have.
        const body = this.data?.json()?.body;
        if (!lifetimes.has(body)) lifetimes.set(body, []);
        const lifetime = { settled: false };
        const settle = (outcome) => {
          lifetime.settled = true;
          return outcome;
        };
        lifetime.outcome = Promise.resolve(promise).then(() => settle("fulfilled"), () => settle("rejected"));
        lifetimes.get(body).push(lifetime);
      };
      // Installed after the worker started, so it sees a handler that looks up
      // registration.showNotification when a push arrives (as sw-push.js does), not one bound at startup.
      const show = self.registration.showNotification.bind(self.registration);
      self.registration.showNotification = async (title, options) => {
        const body = options?.body;
        const member = options == null ? undefined : Object.getOwnPropertyDescriptor(options, "data");
        const data = member?.enumerable && Object.hasOwn(member, "value") ? member.value : undefined;
        const destination = typeof data === "object" && data !== null && Object.getPrototypeOf(data) === Object.prototype
          ? Object.getOwnPropertyDescriptor(data, "url") : undefined;
        const url = destination?.enumerable && Object.hasOwn(destination, "value") && typeof destination.value === "string"
          ? destination.value : undefined;
        await show(title, options);
        // A waitUntil promise of this push was pending when the notification was shown, and every
        // one the push passed fulfilled; that does not prove a promise depended on the notification.
        const all = lifetimes.get(body) ?? [];
        const pending = all.filter(({ settled }) => !settled).length;
        resultFor(body).resolve({ url, plainData: url !== undefined, pending, outcomes: Promise.all(all.map(({ outcome }) => outcome)) });
      };
      return async (body) => {
        const { url, plainData, pending, outcomes } = await resultFor(body).promise;
        return { url, plainData, pending, lifetimes: await outcomes };
      };
    }));
    await setUp("BackgroundService.startObserving", () => cdp.send("BackgroundService.startObserving", { service: "notifications" }));
    await setUp("BackgroundService.setRecording", () => cdp.send("BackgroundService.setRecording", { service: "notifications", shouldRecord: true }));

    /** @param {{ title?: string, body: string, url: unknown }} message */
    const sendAndObserve = async (message) => {
      const body = `${message.body} (${randomUUID()})`;
      const display = Promise.withResolvers();
      let displayed = false;
      const onDisplay = ({ backgroundServiceEvent: e }) => {
        if (e.service !== "notifications" || e.eventName !== "Notification displayed" || e.serviceWorkerRegistrationId !== registrationId) return;
        if (e.eventMetadata.find(({ key }) => key === "Body")?.value !== body) return;
        displayed = true;
        display.resolve(e.eventMetadata.find(({ key }) => key === "Title")?.value);
      };
      cdp.on("BackgroundService.backgroundServiceEventReceived", onDisplay);
      try {
        const shown = await withinFiveSeconds(async () => {
          const [title, notification] = await Promise.all([
            display.promise,
            readNotification.evaluate((read, body) => read(body), body),
            cdp.send("ServiceWorker.deliverPushMessage", { origin: base, registrationId, data: JSON.stringify({ ...message, body }) }),
          ]);
          return { title, ...notification };
        });
        return shown ?? { missed: 1, displayed };
      } finally {
        cdp.off("BackgroundService.backgroundServiceEventReceived", onDisplay);
      }
    };
    const first = await sendAndObserve({ title: "Price drop", body: "Card Name 5 is below $4.50", url: "/items/item_5" });
    const lifetimeFulfilled = ({ pending, lifetimes }) => pending > 0 && lifetimes.every((outcome) => outcome === "fulfilled");
    check("a push shows the titled notification while waitUntil is pending, then fulfills it, and passes the item destination to showNotification", first.title === "Price drop" && first.url === "/items/item_5" && lifetimeFulfilled(first), JSON.stringify(first));
    const odd = await sendAndObserve({ body: "Card Name 7 is back", url: 5 });
    check("a push with no title and a url that is not text shows an untitled notification while waitUntil is pending, then fulfills it, and passes / to showNotification", odd.title === "" && odd.url === "/" && lifetimeFulfilled(odd), JSON.stringify(odd));
  } finally {
    await full.close();
  }

  // Offline, a navigation through the runtime is the browser's own load. The home page is `Public`,
  // so the browser may hold a copy of it. This document has sent a write (the price alert): it asks
  // the server, not that copy, and gets the worker's offline page.
  /** @param {string} want */
  const heading = async (want) => {
    await page.waitForFunction((want) => document.querySelector("h1")?.textContent === want, want, { timeout: 10_000 }).catch(() => {});
    return page.textContent("h1");
  };
  await page.waitForFunction(() => !!navigator.serviceWorker.controller);
  await context.setOffline(true);
  await page.click('header a[href="/"]');
  const afterWrite = await heading("Not available");
  check("offline after a write, a navigation shows the offline page, not a copy from before the write", afterWrite === "Not available", `${afterWrite}`);
  await context.setOffline(false);
  await page.goto(`${base}/items/item_5`);
  await page.reload();
  await page.waitForFunction(() => !!navigator.serviceWorker.controller);
  await context.setOffline(true);
  await page.click('header a[href="/"]');
  const held = await heading("Popular items");
  check("offline, a navigation shows a Public page the browser still holds", held === "Popular items", `${held}`);
  const cacheCdp = await context.newCDPSession(page);
  await cacheCdp.send("Network.clearBrowserCache");
  await cacheCdp.detach();
  await page.click('main a[href="/items/item_5"]');
  const gone = await heading("Not available");
  check("offline navigation shows the offline page", gone === "Not available", `${gone}`);
  await context.setOffline(false);

  // Under the worker, a range of a versioned file still goes to the network as a 206, after the
  // worker has cached the whole file (the cache holds whole files and cannot hold a 206) (#1133).
  await page.goto(`${base}/grading`);
  await page.waitForFunction(() => !!navigator.serviceWorker.controller);
  const underWorker = await page.evaluate(async () => {
    const src = /** @type {HTMLSourceElement} */ (document.querySelector('video source[type="video/mp4"]')).src;
    const length = (await (await fetch(src)).arrayBuffer()).byteLength;
    let cached = false;
    for (let i = 0; i < 50 && !cached; i += 1) {
      cached = !!(await caches.match(src));
      if (!cached) await new Promise((resolve) => setTimeout(resolve, 100));
    }
    const part = await fetch(src, { headers: { range: "bytes=100-199" } });
    const refused = await fetch(src, { headers: { "if-match": '"stale-clip"' } });
    return {
      cached,
      length,
      status: part.status,
      range: part.headers.get("content-range"),
      size: part.headers.get("content-length"),
      bytes: (await part.arrayBuffer()).byteLength,
      refused: { status: refused.status, bytes: (await refused.arrayBuffer()).byteLength },
    };
  });
  check(
    "under the service worker, a range of the clip is a 206 of those bytes after the whole file is cached",
    underWorker.cached && underWorker.status === 206 && underWorker.range === `bytes 100-199/${underWorker.length}` &&
      underWorker.size === "100" && underWorker.bytes === 100,
    JSON.stringify(underWorker),
  );
  check(
    "under the service worker, a stale If-Match on the cached whole clip reaches the server and returns an empty 412",
    underWorker.cached && underWorker.refused.status === 412 && underWorker.refused.bytes === 0,
    JSON.stringify(underWorker),
  );

  const csp = errors.filter((e) => /Content Security Policy|Refused to/.test(e));
  check("no CSP violations", csp.length === 0, csp.join(" | "));
  const other = errors.filter((e) => !/Content Security Policy|Refused to|ERR_INTERNET_DISCONNECTED|Failed to load resource|net::ERR/.test(e));
  check("no other console errors", other.length === 0, other.join(" | "));

  // Compression, as a real browser negotiates it: pages per request, the runtime once at brotli 11.
  // A context without the service worker, whose cache would answer instead of the network.
  const plain = await (await browser.newContext({ serviceWorkers: "block" })).newPage();
  await plain.goto(`${base}/items/item_5`);
  const encodings = await plain.evaluate(async () => {
    const runtime = /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src*="/corten/"]')).src;
    const entries = () => /** @type {PerformanceResourceTiming[]} */ (performance.getEntriesByType("resource"));
    await fetch(runtime, { cache: "no-store" });
    await new Promise((r) => setTimeout(r, 1500)); // the first request starts brotli 11 in the background
    const res = await fetch(runtime, { cache: "no-store" });
    const text = await res.text();
    const timing = entries().filter((e) => e.name === runtime).at(-1);
    return { runtime: text.startsWith("// Corten runtime"), encoded: timing?.encodedBodySize ?? 0, decoded: timing?.decodedBodySize ?? 0 };
  });
  check(
    "the browser gets the runtime compressed",
    encodings.runtime && encodings.encoded > 0 && encodings.encoded < encodings.decoded / 2,
    `${encodings.encoded} of ${encodings.decoded} bytes`,
  );
  const runtimeUrl = await page.evaluate(() => /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src*="/corten/"]')).src);
  const runtimeBr = await fetch(runtimeUrl, { headers: { "accept-encoding": "br" } });
  check("the runtime is sent as brotli", runtimeBr.headers.get("content-encoding") === "br" && (await runtimeBr.text()).startsWith("// Corten runtime"));
  const styleUrl = await page.evaluate(() => /** @type {HTMLLinkElement} */ (document.querySelector('link[rel="stylesheet"]')).href);
  await fetch(styleUrl, { headers: { "accept-encoding": "br" } });
  await page.waitForTimeout(500);
  const style = await fetch(styleUrl, { headers: { "accept-encoding": "br" } });
  check(
    "assets are precompressed once, with their own ETag per coding",
    style.headers.get("content-encoding") === "br" && /-br"$/.test(style.headers.get("etag") ?? ""),
    `${style.headers.get("content-encoding")} ${style.headers.get("etag")}`,
  );
  const zstdStyle = await fetch(styleUrl, { headers: { "accept-encoding": "zstd" } });
  const styleTag = zstdStyle.headers.get("etag") ?? "";
  const styleAgain = await fetch(styleUrl, { headers: { "accept-encoding": "zstd", "if-none-match": styleTag } });
  check(
    "a 304 for a dynamically compressed asset keeps the 200's weak ETag",
    zstdStyle.status === 200 &&
      zstdStyle.headers.get("content-encoding") === "zstd" &&
      styleTag.startsWith('W/"') &&
      (await zstdStyle.text()) === (await style.text()) &&
      styleAgain.status === 304 &&
      styleAgain.headers.get("etag") === styleTag &&
      (await styleAgain.arrayBuffer()).byteLength === 0,
    `${zstdStyle.status} ${styleTag}, then ${styleAgain.status} ${styleAgain.headers.get("etag")}`,
  );
  const iconUrl = await page.evaluate(() => /** @type {HTMLLinkElement} */ (document.querySelector('link[rel="icon"]')).href);
  const icon = await fetch(iconUrl);
  check("the favicon is a versioned SVG asset", icon.ok && /\/assets\//.test(iconUrl) && icon.headers.get("content-type") === "image/svg+xml", `${icon.status} ${iconUrl}`);
  // The path browsers ask for on their own is the same icon, cached a day, and a 304 when kept.
  const iconBytes = await icon.arrayBuffer();
  const fixed = await fetch(`${base}/favicon.ico`, { headers: { accept: "image/avif,image/webp,*/*" } });
  const fixedBytes = await fixed.arrayBuffer();
  const fixedAgain = await fetch(`${base}/favicon.ico`, { headers: { "if-none-match": fixed.headers.get("etag") ?? "" } });
  check(
    "/favicon.ico is the static directory's icon, cached a day, with a 304 for a kept copy",
    fixed.status === 200 &&
      fixed.headers.get("content-type") === "image/svg+xml" &&
      fixed.headers.get("cache-control") === "public, max-age=86400" &&
      Buffer.from(fixedBytes).equals(Buffer.from(iconBytes)) &&
      fixedAgain.status === 304,
    `${fixed.status} ${fixed.headers.get("content-type")} ${fixed.headers.get("cache-control")}, then ${fixedAgain.status}`,
  );
  const zstd = await fetch(`${base}/items/item_5`, { headers: { "accept-encoding": "zstd" } });
  check("pages are compressed with zstd when the client accepts it", zstd.headers.get("content-encoding") === "zstd" && /accept-encoding/.test(zstd.headers.get("vary") ?? ""));
  const br = await fetch(`${base}/items/item_5`, { headers: { "accept-encoding": "gzip, br" } });
  check("pages fall back to gzip, which takes a tie with brotli", br.headers.get("content-encoding") === "gzip" && (await br.text()).includes("Card Name 5"));
  const brFirst = await fetch(`${base}/items/item_5`, { headers: { "accept-encoding": "gzip;q=0.9, br" } });
  check("a client that ranks brotli higher gets brotli", brFirst.headers.get("content-encoding") === "br" && (await brFirst.text()).includes("Card Name 5"));
  for (const weight of ["nan", "inf", "1.5", "-0", "1.0001", "0.1234", ""]) {
    const response = await fetch(`${base}/items/item_5`, {
      headers: { "accept-language": `en;q=${weight}, fr;q=0.5`, "accept-encoding": `zstd;q=${weight}, gzip;q=0.001` },
    });
    check(
      `invalid q=${weight} selects neither the language nor the coding`,
      response.headers.get("content-language") === "fr" && response.headers.get("content-encoding") === "gzip" && (await response.text()).includes("Peu joué"),
    );
  }
  // A page's weak tag is its body's, the same compressed or not; a tag the client names is a 304
  // with no body, type or length, and the browser revisiting the page sends it and shows its copy.
  const tag = br.headers.get("etag") ?? "";
  const notModified = await fetch(`${base}/items/item_5`, { headers: { "accept-encoding": "gzip, br", "if-none-match": tag } });
  const nothing = await notModified.arrayBuffer();
  check(
    "a page's tag the client has is answered 304, with no body",
    /^W\/"[0-9a-f]{16}"$/.test(tag) &&
      zstd.headers.get("etag") === tag &&
      notModified.status === 304 &&
      notModified.headers.get("etag") === tag &&
      nothing.byteLength === 0 &&
      !notModified.headers.has("content-type") &&
      !notModified.headers.has("content-length") &&
      !notModified.headers.has("content-encoding") &&
      /accept-encoding/.test(notModified.headers.get("vary") ?? ""),
    `${tag} ${zstd.headers.get("etag")} ${notModified.status} ${JSON.stringify([...notModified.headers])}`,
  );
  // The browser's revisit sends the tag it kept, and the server's 304 carries no body: the
  // navigation's transfer is its headers alone, and the page shows the copy the browser kept.
  const again = await plain.goto(`${base}/items/item_5`);
  const asked = (await again?.request().allHeaders())?.["if-none-match"];
  const revisit = await plain.evaluate(() => {
    const entry = /** @type {PerformanceNavigationTiming} */ (performance.getEntriesByType("navigation")[0]);
    return { transfer: entry.transferSize, decoded: entry.decodedBodySize, h1: document.querySelector("h1")?.textContent ?? "" };
  });
  check(
    "the browser revisiting a page asks with its tag, is sent no body and shows its copy",
    /^W\/"[0-9a-f]{16}"$/.test(asked ?? "") && revisit.decoded > 5000 && revisit.transfer < 2000 && revisit.h1.includes("Card Name 5"),
    `${asked} ${JSON.stringify(revisit)}`,
  );
  // The runtime's navigation fetch revalidates the same way (Chromium here; this context is
  // ephemeral, where Playwright's WebKit was seen to send every read to the server with no tag, taken
  // to mean it keeps no HTTP cache there, though in a profile on disk it asks: the Back checks
  // below). Chromium
  // sends the document's tag on the first one, though the copy varies on `corten`: the server
  // compares what it rendered, so the swap is sent whole, and the next fetch names the swap's tag.
  const navTags = [];
  plain.on("request", async (request) => {
    const headers = await request.allHeaders();
    if (headers.corten === "nav") navTags.push(headers["if-none-match"] ?? "");
  });
  const navStatuses = await plain.evaluate(async () => {
    const statuses = [];
    for (let i = 0; i < 2; i++) {
      const res = await fetch(location.href, { headers: { corten: "nav" } });
      const length = (await res.text()).length;
      const entry = /** @type {PerformanceResourceTiming[]} */ (performance.getEntriesByName(location.href, "resource")).at(-1);
      statuses.push(`${res.status} ${length} ${entry?.transferSize ?? -1}`);
    }
    return statuses;
  });
  await plain.waitForTimeout(200);
  check(
    "the runtime's navigation fetch sends its tag the second time and gets its copy",
    navTags.length === 2 &&
      (navTags[0] === "" || navTags[0] === tag) &&
      /^W\/"[0-9a-f]{16}"$/.test(navTags[1]) &&
      navTags[1] !== tag &&
      navStatuses.every((s) => /^200 [1-9]/.test(s)) &&
      Number(navStatuses[1].split(" ")[2]) < 2000 &&
      Number(navStatuses[0].split(" ")[2]) > 2000,
    `${JSON.stringify(navTags)} ${JSON.stringify(navStatuses)}`,
  );

  const cross = await fetch(`${base}/items/item_5`, { method: "POST", headers: { "sec-fetch-site": "cross-site", "content-type": "application/x-www-form-urlencoded" }, body: "title=a&email=a@b.c&target_price=1" });
  check("cross-site form post is refused", cross.status === 403);

  // The MCP endpoint is a JSON-only route (App::api). The container is started with
  // AGENT_ORIGINS set to the other loopback name (http://127.0.0.1:18481 for a base on
  // localhost), so an agent's page there may call it.
  const wrongMethod = await fetch(`${base}/mcp`);
  const wrongBody = await wrongMethod.json().catch(() => null);
  check("the MCP endpoint answers a failure as a JSON-RPC error to any client (Api::errors)", wrongMethod.status === 405 && wrongBody?.jsonrpc === "2.0" && wrongBody?.error?.code === -32600, `${wrongMethod.status} ${wrongMethod.headers.get("content-type")}`);
  check("an API route has its own CSP", wrongMethod.headers.get("content-security-policy") === "default-src 'none'; frame-ancestors 'none'");
  // Pages, and the service worker whose imports the push check above ran, require Trusted Types with
  // only the runtime's policy.
  const tt = (/** @type {Response} */ r) => (r.headers.get("content-security-policy") ?? "").includes("; require-trusted-types-for 'script'; trusted-types corten;");
  const [home, worker] = await Promise.all([fetch(base), fetch(`${base}/service-worker.js`)]);
  const script = worker.ok && (worker.headers.get("content-type") ?? "").startsWith("text/javascript");
  check("pages and the service worker require Trusted Types", tt(home) && tt(worker) && script, `page: ${home.headers.get("content-security-policy")}; worker: ${worker.headers.get("content-security-policy")}`);
  // What a page's policy blocks reaches the app (Policy::report_to): a script that writes markup
  // from a string, which Trusted Types refuses, is reported to /csp-reports, and the app reads the
  // violation in it (204, not 415, nor 202 for a body it found none in) whichever shape the browser sends: Firefox a batch in the Reporting
  // API's format, WebKit one report as application/csp-report. (Chromium queues its reports for a
  // local endpoint and does not send them.)
  for (const [name, type, options] of [
    ["Firefox", firefox, { firefoxUserPrefs: { "dom.reporting.delivering.timeout": 1 } }],
    ["WebKit", webkit, {}],
  ]) {
    const other = await type.launch({ headless: true, ...options });
    try {
      const context = await other.newContext();
      /** @type {string[]} */
      const sent = [];
      const answered = new Promise((resolve) => {
        context.on("requestfinished", async (r) => {
          if (!r.url().endsWith("/csp-reports")) return;
          const status = (await r.response())?.status();
          sent.push(`${r.headers()["content-type"]} ${status}`);
          resolve(status);
        });
      });
      const reportingPage = await context.newPage();
      const loaded = await reportingPage.goto(`${base}/items/item_5`);
      const blocked = await reportingPage.evaluate(() => {
        try {
          document.body.insertAdjacentHTML("beforeend", "<b>from a string</b>");
          return false;
        } catch {
          return true;
        }
      });
      const status = await Promise.race([answered, new Promise((resolve) => setTimeout(() => resolve(null), 30000))]);
      check(
        `${name}: a script writing markup from a string is blocked, reported to the app's endpoint and read (Policy::report_to, Violations)`,
        blocked && loaded?.headers()["reporting-endpoints"] === 'csp="/csp-reports"' && status === 204,
        `blocked: ${blocked}; endpoints: ${loaded?.headers()["reporting-endpoints"]}; sent: ${sent.join(", ")}`,
      );
    } finally {
      await other.close();
    }
  }
  // Under the service worker, in each engine, a navigation reaches the server once, counted by the
  // server (the image is built with CARD_MARKET_SMOKE=1, src/smoke.rs): one to a network_only path
  // (the MCP endpoint's 405), a one-time link there whose redirect lands on a page, a form posted to
  // it, and a page the worker answers as any page. A worker that turns on navigation preload and then
  // declines a navigation sends it twice: the browser drops the preload's answer and asks again
  // (#1524). Offline, a network-only navigation is the browser's network error, not the worker's
  // offline page, which a page still gets.
  /** The requests the server counted, by path and query. */
  const counted = async () => {
    const res = await fetch(`${base}/smoke/requests`);
    if (!res.ok) throw new Error(`/smoke/requests is ${res.status}: build the image with --build-arg CARD_MARKET_SMOKE=1`);
    /** @type {Record<string, number>} */
    const seen = {};
    for (const line of (await res.text()).split("\n").filter(Boolean)) {
      const [count, url] = line.split(" ");
      seen[url] = Number(count);
    }
    return seen;
  };
  /** The requests that reached the server while `act` ran, by path and query, after it settles. */
  const allSentBy = async (/** @type {() => Promise<unknown>} */ act) => {
    const before = await counted();
    await act();
    await new Promise((resolve) => setTimeout(resolve, 300));
    const after = await counted();
    return Object.fromEntries(
      Object.entries(after)
        .filter(([url, n]) => !url.startsWith("/smoke/requests") && n !== (before[url] ?? 0))
        .map(([url, n]) => [url, n - (before[url] ?? 0)]),
    );
  };
  /** The same without the offline page, which a worker asks for whenever it installs. */
  const sentBy = async (/** @type {() => Promise<unknown>} */ act) =>
    Object.fromEntries(Object.entries(await allSentBy(act)).filter(([url]) => !url.startsWith("/offline")));
  const once = (/** @type {Record<string, number>} */ sent, /** @type {string[]} */ urls) =>
    Object.keys(sent).sort().join() === [...urls].sort().join() && Object.values(sent).every((n) => n === 1);
  for (const [name, type] of /** @type {const} */ ([["Chromium", chromium], ["Firefox", firefox], ["WebKit", webkit]])) {
    const own = name === "Chromium" ? null : steady(await type.launch({ headless: true }));
    const swContext = await (own ?? browser).newContext();
    try {
      const sw = await swContext.newPage();
      // The browser has a cookie before the worker installs, as a signed-in visitor's has.
      await swContext.addCookies([{ name: "session", value: "ann", url: base }]);
      const install = await allSentBy(async () => {
        await sw.goto(`${base}/`);
        await sw.waitForFunction(() => !!navigator.serviceWorker.controller, null, { timeout: 10000 }).catch(() => {});
      });
      const worker = await sw.evaluate(async () => {
        const reg = await navigator.serviceWorker.getRegistration();
        const preload = reg?.navigationPreload ? (await reg.navigationPreload.getState()).enabled : "unsupported";
        return { controlled: !!navigator.serviceWorker.controller, preload };
      });
      const under = `${name}: under the service worker (${JSON.stringify(worker)}),`;
      // Every engine's worker controls the page; one that does not cannot have its requests counted.
      check(`${under} a service worker controls the page`, worker.controlled, worker.controlled ? "controlled" : "no controller 10 s after loading /");
      if (!worker.controlled) continue;
      const kept = await sw.evaluate(async () => (await caches.match("/offline"))?.status);
      const nobody = `${under} the offline page the worker keeps was asked for with no cookie`;
      const asked = `kept: ${kept}; ${JSON.stringify(install)}`;
      // Playwright's WebKit on Windows was seen to send them on every such fetch, a page's too.
      const omits = await allSentBy(() => sw.evaluate(async () => void (await fetch("/offline", { credentials: "omit", cache: "no-store" }))));
      if (omits["/offline?cookie"]) skip(nobody, `this browser sends cookies with a fetch that leaves them out (${asked})`);
      else check(nobody, kept === 200 && install["/offline"] === 1 && !install["/offline?cookie"], asked);
      /** @type {number | undefined} */
      let status;
      const mcp = await sentBy(async () => (status = (await sw.goto(`${base}/mcp`))?.status()));
      check(`${under} a navigation to a network-only path (/mcp) reaches the server once`, once(mcp, ["/mcp"]) && status === 405, `${status}: ${JSON.stringify(mcp)}`);
      const link = await sentBy(() => sw.goto(`${base}/smoke/once?code=${name}`));
      const landed = `${new URL(sw.url()).pathname} ${await sw.textContent("h1")}`;
      check(
        `${under} a one-time network-only link is sent once and its redirect lands on the page it names`,
        once(link, [`/smoke/once?code=${name}`, "/smoke/landed"]) && landed === "/smoke/landed Landed",
        `${landed}: ${JSON.stringify(link)}`,
      );
      const posted = await sentBy(async () => {
        // Armed first: the redirect lands on the URL already loaded, so a URL or load-state wait could pass on the old document.
        const loaded = sw.waitForEvent("load");
        await sw.evaluate(() => {
          const form = document.createElement("form");
          form.method = "post";
          form.action = "/smoke/once";
          document.body.append(form);
          form.submit();
        });
        await loaded;
        await sw.waitForURL(`${base}/smoke/landed`);
      });
      check(`${under} a form posted to a network-only path is sent once and redirected`, once(posted, ["/smoke/once", "/smoke/landed"]), JSON.stringify(posted));
      const page = await sentBy(() => sw.goto(`${base}/smoke/landed?again=${name}`));
      check(`${under} a navigation to any other page reaches the server once`, once(page, [`/smoke/landed?again=${name}`]), JSON.stringify(page));
      const offline = `${under} offline, a network-only navigation fails as the network does and a page gets the offline page`;
      await swContext.setOffline(true);
      // Each in a page of its own: a failed navigation's error page would interrupt the next.
      const [first, second] = [await swContext.newPage(), await swContext.newPage()];
      const offlineMcp = await first.goto(`${base}/mcp`).then((r) => `${r?.status()}`, (e) => String(e).split("\n")[0]);
      const offlinePage = await second.goto(`${base}/smoke/landed?offline=${name}`).then(() => second.textContent("h1"), (e) => String(e).split("\n")[0]);
      await swContext.setOffline(false);
      const detail = `network-only: ${offlineMcp}; page: ${offlinePage}`;
      // Playwright's Firefox does not take the worker's requests offline: the page comes from the server.
      if (offlinePage === "Landed") skip(offline, `offline emulation did not reach the worker's requests (${detail})`);
      else check(offline, !/^\d+$/.test(offlineMcp) && offlinePage === "Not available", detail);
    } finally {
      await swContext.close();
      await own?.close();
    }
  }
  // Back to a page that is the same for everyone (`Public`, kept a minute: src/smoke.rs) shows it
  // from the browser's own HTTP cache while its lifetime lasts, with no request to the server: the
  // runtime's navigation is a plain `fetch`, and its answer goes out `private` with the page's
  // `max-age` (docs/design.md#choice-no-page-snapshot). Back to a private page (`no-cache`) reaches
  // the server, so the count sees a traversal's request. After a write the runtime sent (a
  // `data-patch` form posted to /smoke/once, which redirects to Landed), Back to a `Public` page
  // kept before it asks the server once (`no-cache`), and a later Back takes the copy that read
  // refreshed, and so after a write answered 204 and in a document a write's next page loaded in
  // full. Each engine runs in a profile on disk, as a browser's is: in an ephemeral context
  // Playwright's WebKit was seen to send every read to the server with no tag (taken to mean it
  // keeps no HTTP cache there). WebKit runs without the service worker, under which it sends every
  // such `fetch` to the server again.
  for (const [name, type] of /** @type {const} */ ([["Chromium", chromium], ["Firefox", firefox], ["WebKit", webkit]])) {
    const profile = mkdtempSync(join(tmpdir(), "card-market-back-"));
    const kept = await type.launchPersistentContext(profile, { headless: true, serviceWorkers: name === "WebKit" ? "block" : "allow" });
    try {
      const page = quiet(retrying(await kept.newPage()));
      const go = (/** @type {string} */ to) =>
        page.evaluate((to) => /** @type {any} */ (window).navigation.navigate(to).finished.then(() => document.querySelector("h1")?.textContent), to);
      const back = () => page.evaluate(() => /** @type {any} */ (window).navigation.back().finished.then(() => document.querySelector("h1")?.textContent));
      await page.goto(`${base}/grading`);
      await page.waitForFunction(() => typeof (/** @type {any} */ (window)).__hydratedAt === "number");
      const shared = `/smoke/shared?back=${name}`;
      const first = await sentBy(() => go(shared));
      await go("/grading");
      /** @type {unknown} */
      let shown;
      const again = await sentBy(async () => (shown = await back()));
      const runs = name === "WebKit" ? " (no service worker)" : "";
      check(
        `${name}${runs}: Back to a Public page within its max-age is shown from the browser's cache, with no request to the server`,
        once(first, [shared]) && Object.keys(again).length === 0 && shown === "Shared",
        `first visit: ${JSON.stringify(first)}; Back: ${JSON.stringify(again)}, showing ${shown}`,
      );
      const own = `/smoke/landed?back=${name}`;
      await go(own);
      await go("/grading");
      const read = await sentBy(async () => (shown = await back()));
      check(`${name}${runs}: Back to a private page reaches the server once`, once(read, [own]) && shown === "Landed", `${JSON.stringify(read)}, showing ${shown}`);
      const written = `/smoke/shared?write=${name}`;
      const firstRead = await sentBy(() => go(written));
      const wrote = await sentBy(async () => {
        await page.evaluate(() => {
          const form = document.createElement("form");
          form.method = "post";
          form.action = "/smoke/once";
          form.setAttribute("data-patch", "");
          document.querySelector("main")?.append(form);
          form.requestSubmit();
        });
        await page.waitForFunction(() => location.pathname === "/smoke/landed" && document.querySelector("h1")?.textContent === "Landed" && !document.querySelector("main[aria-busy]"));
      });
      const asked = await sentBy(async () => (shown = await back()));
      const afterWrite = shown;
      await go("/grading");
      const later = await sentBy(async () => (shown = await back()));
      check(
        `${name}${runs}: after a write the runtime sent, Back to a Public page kept before it reaches the server once, and a later Back is shown from the cache`,
        once(firstRead, [written]) &&
          once(wrote, ["/smoke/once", "/smoke/landed"]) &&
          once(asked, [written]) &&
          afterWrite === "Shared" &&
          Object.keys(later).length === 0 &&
          shown === "Shared",
        `first visit: ${JSON.stringify(firstRead)}; write: ${JSON.stringify(wrote)}; Back: ${JSON.stringify(asked)}, showing ${afterWrite}; later Back: ${JSON.stringify(later)}, showing ${shown}`,
      );
      // A data-patch write to /smoke/shared, answered 204: the runtime draws nothing and the page
      // stays, but the write can change any page all the same. Resolves with the address once the
      // form is no longer busy.
      const quietWrite = () =>
        page.evaluate(
          () =>
            new Promise((resolve) => {
              const form = document.createElement("form");
              form.method = "post";
              form.action = "/smoke/shared";
              form.setAttribute("data-patch", "");
              document.querySelector("main")?.append(form);
              const done = () => resolve(location.pathname);
              new MutationObserver(() => form.hasAttribute("aria-busy") || done()).observe(form, { attributes: true, attributeFilter: ["aria-busy"] });
              setTimeout(() => resolve("still busy after 10 s"), 10000);
              form.requestSubmit();
            }),
        );
      const saved = `/smoke/shared?saved=${name}`;
      const savedRead = await sentBy(() => go(saved));
      await go("/grading");
      /** @type {unknown} */
      let stayed;
      const save = await sentBy(async () => (stayed = await quietWrite()));
      const savedBack = await sentBy(async () => (shown = await back()));
      const afterSave = shown;
      await go("/grading");
      const savedLater = await sentBy(async () => (shown = await back()));
      check(
        `${name}${runs}: after a write answered 204, Back to a Public page kept before it reaches the server once, and a later Back is shown from the cache`,
        once(savedRead, [saved]) &&
          once(save, ["/smoke/shared"]) &&
          stayed === "/grading" &&
          once(savedBack, [saved]) &&
          afterSave === "Shared" &&
          Object.keys(savedLater).length === 0 &&
          shown === "Shared",
        `first visit: ${JSON.stringify(savedRead)}; write: ${JSON.stringify(save)}, on ${stayed}; Back: ${JSON.stringify(savedBack)}, showing ${afterSave}; later Back: ${JSON.stringify(savedLater)}, showing ${shown}`,
      );
      // The HTTP cache outlives a document. A runtime navigation to a page in another layout
      // (/smoke/apart has no site header) loads it in full; after a write, the document it loads
      // asks the server for a page the first time it reads it, as the one that wrote would have.
      const inFull = async (/** @type {string} */ to) => {
        const loaded = page.waitForEvent("load");
        await page.evaluate((to) => {
          const w = /** @type {any} */ (window);
          w.__left = true;
          const { committed, finished } = w.navigation.navigate(to);
          committed.catch(() => {});
          finished.catch(() => {});
        }, to);
        await loaded;
        await page.waitForFunction(() => !(/** @type {any} */ (window)).__left && typeof (/** @type {any} */ (window)).__hydratedAt === "number");
        return page.evaluate(() => document.querySelector("h1")?.textContent);
      };
      const across = `/smoke/shared?reload=${name}`;
      await page.goto(`${base}/grading`);
      await page.waitForFunction(() => typeof (/** @type {any} */ (window)).__hydratedAt === "number");
      const acrossRead = await sentBy(() => go(across));
      const apart = await inFull("/smoke/apart");
      const acrossSave = await sentBy(async () => (stayed = await quietWrite()));
      const graded = await inFull("/grading");
      const reread = await sentBy(async () => (shown = await go(across)));
      const afterReload = shown;
      await go("/grading");
      const rereadLater = await sentBy(async () => (shown = await go(across)));
      check(
        `${name}${runs}: after a write, a document loaded in full asks the server for a Public page kept before it once, and a later read is shown from the cache`,
        once(acrossRead, [across]) &&
          apart === "Apart" &&
          once(acrossSave, ["/smoke/shared"]) &&
          stayed === "/smoke/apart" &&
          graded !== "Apart" &&
          once(reread, [across]) &&
          afterReload === "Shared" &&
          Object.keys(rereadLater).length === 0 &&
          shown === "Shared",
        `first visit: ${JSON.stringify(acrossRead)}; ${apart}, write: ${JSON.stringify(acrossSave)} on ${stayed}; then ${graded}, visit: ${JSON.stringify(reread)}, showing ${afterReload}; later visit: ${JSON.stringify(rereadLater)}, showing ${shown}`,
      );
    } finally {
      await kept.close();
      // Windows can still hold a file of the closed browser's profile for a moment: left behind
      // then, in the system's temporary folder, rather than failing the run.
      try {
        rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
      } catch (error) {
        console.log(`left ${profile}: ${error}`);
      }
    }
  }
  // The grading page's condition clip plays from the embedded files in every engine: each byte range
  // the browser asks for is answered 206 (WebKit also reads the file once without one, a 200; a
  // request the browser drops shows as status 0), it seeks to the clip's last part, and the
  // reader's captions show there (#1133). The clip is 8 KB, so the first range may be the whole
  // file; the Rust tests cover ranges inside a file. The reader's track is the `default`: Chromium
  // and Firefox show it unasked, while WebKit leaves captions to its own caption setting, so there
  // the smoke turns the track on and checks the same cue. Playwright's WebKit on Windows lands a
  // seek on the clip's start whatever server sends it (a plain Node one too), so it is skipped
  // there; on Linux, as in CI, it makes the whole check.
  for (const [name, type] of /** @type {const} */ ([["Chromium", chromium], ["Firefox", firefox], ["WebKit", webkit]])) {
    const clipCheck = `${name}: the grading page's clip plays from its embedded file by byte ranges, seeks, and shows the reader's captions there`;
    if (name === "WebKit" && process.platform === "win32") {
      skip(clipCheck, "Playwright's WebKit on Windows lands a seek on a video's start");
      continue;
    }
    const own = name === "Chromium" ? null : steady(await type.launch({ headless: true }));
    const clipContext = await (own ?? browser).newContext();
    try {
      const clipPage = await clipContext.newPage();
      /** @type {string[]} */
      const answers = [];
      clipPage.on("response", (r) => {
        if (/\/grading\/condition\.(webm|mp4)$/.test(new URL(r.url()).pathname)) answers.push(`${r.request().headers()["range"] ?? "whole"}: ${r.status()} ${r.headers()["content-range"] ?? "-"}`);
      });
      await clipPage.goto(`${base}/grading`);
      const clip = await clipPage.evaluate(async (/** @type {boolean} */ askFirst) => {
        const within = (/** @type {Promise<unknown>} */ p, /** @type {string} */ what) =>
          Promise.race([p, new Promise((_, reject) => setTimeout(() => reject(new Error(`no ${what} in 10 s`)), 10000))]);
        const video = /** @type {HTMLVideoElement} */ (document.querySelector("video"));
        const track = /** @type {HTMLTrackElement} */ (video.querySelector("track[default]"));
        try {
          if (video.readyState < 1) {
            await within(new Promise((resolve, reject) => {
              video.addEventListener("loadedmetadata", resolve, { once: true });
              video.addEventListener("error", () => reject(new Error(`video error ${video.error?.code}`)), { once: true });
            }), "metadata");
          }
          const unasked = track.track.mode;
          if (askFirst && unasked !== "showing") track.track.mode = "showing";
          if (track.readyState !== 2) await within(new Promise((resolve) => track.addEventListener("load", resolve, { once: true })), "captions");
          video.currentTime = 4.5;
          await within(new Promise((resolve) => video.addEventListener("seeked", resolve, { once: true })), "seek");
          const cue = [...(track.track.cues ?? [])].find((c) => c.startTime <= video.currentTime && video.currentTime < c.endTime);
          return { at: video.currentTime, duration: video.duration, src: video.currentSrc.split("/").pop(), lang: track.srclang, unasked, mode: track.track.mode, cue: cue instanceof VTTCue ? cue.text : null };
        } catch (e) {
          return { error: String(e), src: video?.currentSrc, state: video?.readyState, track: track?.readyState };
        }
      }, name === "WebKit");
      check(
        clipCheck,
        !("error" in clip) && Math.abs(clip.at - 4.5) < 0.6 && clip.mode === "showing" &&
          (name === "WebKit" || clip.unasked === "showing") && clip.lang === "en" &&
          clip.cue?.startsWith("Moderately Played") === true &&
          answers.some((a) => /^bytes=\S+: 206 bytes /.test(a)) &&
          answers.every((a) => /^whole: (200|0) /.test(a) || /^bytes=\S+: (206 bytes |0 )/.test(a)),
        `${JSON.stringify(clip)}; ${answers.join(", ")}`,
      );
    } finally {
      await clipContext.close();
      await own?.close();
    }
  }
  // Without JavaScript, in each engine (the `scripting` media feature is the engine's): the
  // listings' sort button, which only the script makes work, is not drawn, and the listings are in
  // the server's order, cheapest first.
  for (const [name, type] of /** @type {const} */ ([["Chromium", chromium], ["Firefox", firefox], ["WebKit", webkit]])) {
    const own = name === "Chromium" ? null : steady(await type.launch({ headless: true }));
    const plainContext = await (own ?? browser).newContext({ javaScriptEnabled: false });
    try {
      const plain = await plainContext.newPage();
      await plain.goto(`${base}/items/item_5`);
      const sortShown = await plain.isVisible("[data-scope=listing-sort] > button");
      // The cents each row gives its ref (`ref={row.with(sort_cents(l))}`), as JSON.
      const cents = await plain.$$eval("[data-scope=listing-sort] tbody tr", (rows) => rows.map((r) => Number(JSON.parse(r.getAttribute("data-ref-value") ?? "null"))));
      check(
        `${name} without JavaScript: the listings' sort button is not drawn, and the listings are cheapest first`,
        !sortShown && cents.length > 1 && cents.every((c, i) => i === 0 || cents[i - 1] <= c),
        `sort shown: ${sortShown}; ${cents.slice(0, 5).join(" ")}`,
      );
    } finally {
      await plainContext.close();
      await own?.close();
    }
  }
  // A full document denies the powerful features no page uses: Chromium reads the header (no
  // console warning for a name it does not know, but `bluetooth` where the build has no Web
  // Bluetooth, as on Linux) and refuses them; a navigation is not sent it.
  const denied = await browser.newPage();
  const deniedLog = [];
  denied.on("console", (m) => (m.type() === "error" || m.type() === "warning") && deniedLog.push(`${m.type()}: ${m.text()}`));
  await denied.goto(base);
  const stillAllowed = await denied.evaluate(() => {
    const policy = /** @type {any} */ (document).featurePolicy;
    return ["camera", "microphone", "geolocation", "payment", "usb", "accelerometer", "window-management"].filter((name) => policy.allowsFeature(name));
  });
  const noBluetooth = await denied.evaluate(() => !("bluetooth" in navigator));
  const linuxBluetooth = (/** @type {string} */ line) => noBluetooth && line.endsWith("Unrecognized feature: 'bluetooth'.");
  const policyLines = deniedLog.filter((line) => line.includes("Permissions-Policy"));
  const warned = policyLines.filter((line) => !linuxBluetooth(line)).length > 0 || policyLines.length > 1;
  const nav = await fetch(base, { headers: { corten: "nav" } });
  check("a full document denies powerful features, with no warning but Linux's one for bluetooth, and a navigation is not sent the header", stillAllowed.length === 0 && !warned && (home.headers.get("permissions-policy") ?? "").includes("camera=()") && nav.headers.get("permissions-policy") === null, `allowed: ${stillAllowed.join(",")}; ${deniedLog.join(" | ")}; nav: ${nav.headers.get("permissions-policy")}`);
  await denied.close();
  const baseUrl = new URL(base);
  const otherOrigin = `${baseUrl.protocol}//${baseUrl.hostname === "localhost" ? "127.0.0.1" : "localhost"}:${baseUrl.port}`;
  // A page at one origin calling the endpoint at another. Both are this server's loopback names
  // (Chromium keeps loopback pages from reaching loopback servers only when the page is not
  // local), and the page's own CSP is bypassed so that only CORS decides.
  const agents = await browser.newContext({ bypassCSP: true });
  /** Calls tools/list from a page at `pageOrigin` on the endpoint at `apiOrigin`: the tool count, or "blocked". */
  const callFrom = async (pageOrigin, apiOrigin) => {
    const agent = await agents.newPage();
    await agent.goto(`${pageOrigin}/robots.txt`);
    const result = await agent.evaluate(async (url) => {
      try {
        const res = await fetch(url, {
          method: "POST",
          headers: { "content-type": "application/json", authorization: "Bearer dev-token" },
          body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }),
        });
        return String((await res.json()).result?.tools?.length);
      } catch {
        return "blocked";
      }
    }, `${apiOrigin}/mcp`);
    await agent.close();
    return result;
  };
  const allowed = await callFrom(otherOrigin, base);
  check("an allowed origin calls the API from the browser (preflight, then the write)", allowed === "2", allowed);
  const stranger = await callFrom(base, otherOrigin);
  check("any other origin is blocked by the browser", stranger === "blocked", stranger);
  await agents.close();

  // An agent's host draws items.get's view (scripts/smoke/mcp-apps.mjs), in each engine.
  const mcpHost = await startHost(base, "dev-token");
  try {
    for (const [name, type] of /** @type {const} */ ([["Chromium", chromium], ["Firefox", firefox], ["WebKit", webkit]])) {
      const own = name === "Chromium" ? null : steady(await type.launch({ headless: true }));
      try {
        await mcpAppView(own ?? browser, name, mcpHost, { id: "item_5", title: "Card Name 5" }, check);
        await mcpAppBridge(own ?? browser, name, mcpHost, { id: "item_5", title: "Card Name 5" }, check);
      } finally {
        await own?.close();
      }
    }
  } finally {
    await mcpHost.close();
  }

  // A partner's page frames an item's card: the origin EMBED_ORIGINS names may (the other loopback
  // name, as for agents), any other may not, and the item's own page may be framed by no one. Each
  // parent page is made here, at its origin, with no policy of its own, so only the framed page's
  // frame-ancestors decides. Chromium keeps a page it did not load from an address from framing a
  // loopback server unless the page may reach the local network, so the parents are given that,
  // and each is a loopback name; a frame counts as blocked only when its response blocked it.
  const framing = await browser.newContext();
  await framing.grantPermissions(["local-network-access"]);
  /** The card's title as the frame at `parentOrigin` shows `path`, "blocked", or why it failed. */
  const framedFrom = async (/** @type {string} */ parentOrigin, /** @type {string} */ path) => {
    const parent = await framing.newPage();
    /** @type {string | undefined} */
    let failure;
    parent.on("requestfailed", (request) => {
      if (request.url() === `${base}${path}`) failure = request.failure()?.errorText;
    });
    await parent.route(`${parentOrigin}/partner`, (route) =>
      route.fulfill({ contentType: "text/html", body: `<!DOCTYPE html><title>Partner</title><iframe src="${base}${path}"></iframe>` }),
    );
    await parent.goto(`${parentOrigin}/partner`);
    const frame = await (await parent.waitForSelector("iframe")).contentFrame();
    await frame?.waitForLoadState("load").catch(() => {});
    const title = await frame?.locator("strong").first().textContent({ timeout: 3000 }).catch(() => null);
    await parent.close();
    return title ?? (failure === "net::ERR_BLOCKED_BY_RESPONSE" ? "blocked" : (failure ?? "nothing shown"));
  };
  const card = await fetch(`${base}/embed/items/item_5`);
  const itemPage = await fetch(`${base}/items/item_5`);
  check(
    "an item's card names the partner that may frame it, and sends no X-Frame-Options; the item page denies every frame",
    (card.headers.get("content-security-policy") ?? "").includes(`frame-ancestors ${otherOrigin};`) &&
      card.headers.get("x-frame-options") === null &&
      (itemPage.headers.get("content-security-policy") ?? "").includes("frame-ancestors 'none';") &&
      itemPage.headers.get("x-frame-options") === "DENY",
    `${card.headers.get("content-security-policy")} | ${card.headers.get("x-frame-options")} | ${itemPage.headers.get("x-frame-options")}`,
  );
  const partnerSees = await framedFrom(otherOrigin, "/embed/items/item_5");
  check("the partner's page shows an item's card in a frame", partnerSees === "Card Name 5", partnerSees);
  const strangerSees = await framedFrom(`http://[::1]:${baseUrl.port}`, "/embed/items/item_5");
  check("another site's frame of the card is blocked by the browser", strangerSees === "blocked", strangerSees);
  const itemFramed = await framedFrom(otherOrigin, "/items/item_5");
  check("the partner's frame of the item page is blocked by the browser", itemFramed === "blocked", itemFramed);
  await framing.close();

  // Cache headers: the home page is the same for every visitor, so a CDN may keep it; with the
  // visitor's cookie it is theirs alone, and other pages are private unless they say otherwise.
  const cacheOf = async (/** @type {string} */ path, /** @type {Record<string, string>} */ headers = {}) =>
    (await fetch(`${base}${path}`, { headers })).headers.get("cache-control") ?? "";
  const shared = await cacheOf("/");
  check("a public page may be kept by shared caches", shared === "public, max-age=60, stale-while-revalidate=600", shared);
  const mine = await cacheOf("/", { cookie: "session=abc" });
  check("the same page requested with a cookie is private", mine === "private, no-cache", mine);
  const item = await cacheOf("/items/item_5");
  check("other pages are private by default", item === "private, no-cache", item);

  // What a crawler and a load balancer see: an old address moved for good, a category's
  // structured data and longer shared lifetime, and readiness once the item source answers.
  const old = await fetch(`${base}/item/item_5`, { redirect: "manual" });
  check("an old address is a permanent redirect", old.status === 301 && old.headers.get("location") === "/items/item_5", `${old.status} ${old.headers.get("location")}`);
  const category = await fetch(`${base}/categories/promo`);
  const categoryCache = category.headers.get("cache-control") ?? "";
  check("a category page may be kept longer by shared caches", categoryCache.includes("s-maxage=3600"), categoryCache);
  check("a category page carries its breadcrumbs as structured data", (await category.text()).includes('"@type":"BreadcrumbList"'));
  const ready = await fetch(`${base}/health/ready`);
  check("the app is ready once its item source answers", ready.status === 200, String(ready.status));

  // In French the item page is French throughout: its prices as French writes US dollars, the
  // ratings with a decimal comma, and the conditions the catalog names (the fixture's cheapest
  // listing is Lightly Played; the rest are "Near Mint, English", shown as the item API sent it).
  const french = await (await fetch(`${base}/items/item_5`, { headers: { "accept-language": "fr" } })).text();
  const cheapest = new Intl.NumberFormat("fr", { style: "currency", currency: "USD" }).format(0.79);
  check(
    "in French a price, a rating and a condition are French",
    french.includes(cheapest) && french.includes("4,58 ★ (274)") && french.includes("Peu joué") && !french.includes("$0.79"),
    [cheapest, "4,58 ★ (274)", "Peu joué"].map((t) => `${t}: ${french.includes(t)}`).join(", "),
  );

  // A partner's service sets alerts with its API key as a bearer token (`API_KEYS`); without one
  // it is a JSON 401 whose `WWW-Authenticate` names the scheme, and the form's rules answer with
  // the fields.
  const alertFrom = (/** @type {Record<string, string>} */ headers, body = { id: "item_5", email: "ada@example.com", target_price: "1.00" }) =>
    fetch(`${base}/api/alerts`, { method: "POST", headers: { "content-type": "application/json", ...headers }, body: JSON.stringify(body) });
  const anonymous = await alertFrom({});
  const anonymousBody = await anonymous.json().catch(() => null);
  check(
    "a partner write without an API key is a Problem Details 401 that says what to send",
    anonymous.status === 401 && anonymous.headers.get("content-type") === "application/problem+json" && anonymous.headers.get("www-authenticate") === 'Bearer realm="partners"' && anonymousBody?.status === 401 && anonymousBody?.detail === "Send a valid partner API key as a bearer token.",
    `${anonymous.headers.get("content-type")} ${anonymous.headers.get("www-authenticate")} ${JSON.stringify(anonymousBody)}`,
  );
  const wrong = await alertFrom({ authorization: "Bearer wrong" });
  check("a wrong key is a 401 that says the token is not valid", wrong.status === 401 && wrong.headers.get("www-authenticate") === 'Bearer realm="partners", error="invalid_token"', `${wrong.status} ${wrong.headers.get("www-authenticate")}`);
  const keyed = await alertFrom({ authorization: "Bearer dev-key" });
  const keyedBody = await keyed.json().catch(() => null);
  check("with its key the partner's alert is set", keyed.status === 200 && keyedBody?.partner === "dev" && /^Alert set: /.test(keyedBody?.message ?? ""), JSON.stringify(keyedBody));
  const refused = await alertFrom({ authorization: "Bearer dev-key" }, { id: "item_5", email: "ada", target_price: "1.00" });
  const refusedBody = await refused.json().catch(() => null);
  check("a field the rules refuse is a 422 with the field", refused.status === 422 && typeof refusedBody?.fields?.email === "string", JSON.stringify(refusedBody));

  // Writes are limited per client address (20 a minute), a key no partner has included, so
  // guessing keys is limited too. The container trusts Docker's networks as its proxies
  // (`PROXIES`), so each address below is the client its proxy forwarded.
  const writeAs = (/** @type {string} */ address, key = "guess") => alertFrom({ authorization: `Bearer ${key}`, "x-forwarded-for": address });
  // Addresses of this run's own, so a second run against the same container starts at zero.
  const octet = () => 1 + Math.floor(Math.random() * 254);
  const limited = `198.51.${octet()}.${octet()}`;
  // Until the first 429: if the minute turns during the loop, the count starts again, so up to
  // twice the limit may pass first.
  const statuses = [];
  let over = await writeAs(limited);
  for (; over.status !== 429 && statuses.length < 41; over = await writeAs(limited)) statuses.push(over.status);
  const wait = Number(over.headers.get("retry-after"));
  check("an address past its writes a minute is a 429 with Retry-After", statuses.length >= 20 && statuses.every((s) => s === 401) && over.status === 429 && wait >= 1 && wait <= 60, `${statuses.length} x ${statuses[0]} then ${over.status} after ${wait}s`);
  const elsewhere = await writeAs(`203.0.${octet()}.${octet()}`);
  check("another forwarded address has its own count", elsewhere.status === 401, String(elsewhere.status));
  const asPartner = await writeAs(limited, "dev-key");
  check("a partner's alert from a limited address is counted as the partner's", asPartner.status === 200, String(asPartner.status));
  const stillReads = await fetch(`${base}/items/item_5`, { headers: { "x-forwarded-for": limited } });
  check("reads from a limited address still pass", stillReads.status === 200, String(stillReads.status));

  // Requests a client sends in one write, one with a body among them, are each answered, in
  // order, with the bytes each gets alone on a connection of its own (all but `Date` and
  // `Connection`). Corten's connection reads and answers them all, the one with the body too.
  const { hostname, port, host } = new URL(base);
  const raw = (/** @type {string} */ text) =>
    /** @type {Promise<string>} */ (
      new Promise((resolve, reject) => {
        const socket = connect(Number(port), hostname);
        /** @type {Buffer[]} */
        const got = [];
        socket.setTimeout(10_000, () => socket.destroy(new Error("the server did not close the connection in 10 s")));
        socket.on("connect", () => socket.write(text, "latin1"));
        socket.on("data", (piece) => got.push(piece));
        socket.on("error", reject);
        socket.on("close", () => resolve(Buffer.concat(got).toString("latin1")));
      })
    );
  const alert = JSON.stringify({ id: "item_5", email: "ada@example.com", target_price: "1.00" });
  // A write from an address of its own each time, so each is that address's first.
  const write = () =>
    `POST /api/alerts HTTP/1.1\r\nhost: ${host}\r\nauthorization: Bearer guess\r\nx-forwarded-for: 192.0.2.${octet()}\r\ncontent-type: application/json\r\ncontent-length: ${alert.length}\r\n`;
  const asks = () => [
    [`GET /api/items/item_5 HTTP/1.1\r\nhost: ${host}\r\n`, ""],
    [`HEAD /api/items/item_5 HTTP/1.1\r\nhost: ${host}\r\n`, ""],
    [write(), alert],
    // An item the fixture does not have: the answer behind the body is a 404, unlike the first.
    [`GET /api/items/item_6 HTTP/1.1\r\nhost: ${host}\r\n`, ""],
  ];
  const closing = "connection: close\r\n";
  const alone = [];
  for (const [head, body] of asks()) alone.push(await raw(`${head}${closing}\r\n${body}`));
  const together = await raw(asks().map(([head, body], at, all) => `${head}${at === all.length - 1 ? closing : ""}\r\n${body}`).join(""));
  const less = (/** @type {string} */ sent) => sent.replace(/^(date|connection): .*\r\n/gim, "");
  // The status each gets alone. Together they are read as one string: a body does not end in a
  // line break, so the answer behind it does not begin a line and cannot be found by one.
  const lines = alone.map((sent) => /^HTTP\/1\.1 (\d{3}) /.exec(sent)?.[1] ?? "none").join(" ");
  const same = less(together) === alone.map(less).join("");
  check(
    "requests sent in one write, one with a body among them, are each answered in order as each is alone",
    lines === "200 200 401 404" && same,
    `${lines} alone; ${together.length} bytes together, ${alone.map((sent) => sent.length).join(" + ")} alone, ${same ? "the same" : "not the same"} but for Date and Connection`,
  );

  // Back and forward restore a page from memory. Playwright turns the back/forward cache off, and
  // its default headless shell never restores a page; the full Chromium in headless mode does.
  const restoring = steady(
    await chromium.launch({
      channel: "chromium",
      headless: true,
      ignoreDefaultArgs: ["--disable-back-forward-cache"],
    }),
  );
  try {
    const tab = await (await restoring.newContext()).newPage();
    await tab.addInitScript(() =>
      addEventListener("pageshow", (event) => event.persisted && ((/** @type {any} */ (window)).__restored = true)),
    );
    await tab.goto(`${base}/items/item_5`);
    // A fresh profile installs the app's service worker, which claims the open page, and Chrome
    // never keeps a page a worker claimed. Load it again once the worker controls the profile.
    await tab.waitForFunction(() => navigator.serviceWorker?.controller != null, null, { timeout: 5000 }).catch(() => {});
    await tab.goto(`${base}/items/item_5`);
    // The runtime and the page's handler modules are loaded.
    await tab.evaluate(async () => {
      const { ready } = await import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src$="/corten.js"]')).src);
      await ready;
    });
    await tab.goto(`${base}/robots.txt`);
    await tab.goBack({ waitUntil: "commit" });
    const restored = await tab
      .waitForFunction(() => (/** @type {any} */ (window)).__restored === true, null, { timeout: 3000 })
      .then(() => true, () => false);
    const reasons = restored
      ? ""
      : await tab.evaluate(() => JSON.stringify((/** @type {any} */ (performance.getEntriesByType("navigation")[0]))?.notRestoredReasons ?? null));
    check("going back restores the page from the back/forward cache", restored, reasons);
  } finally {
    await restoring.close();
  }
} finally {
  await browser.close();
}
console.log(failures.length ? `${failures.length} failed` : "all passed");
process.exit(failures.length ? 1 : 0);
