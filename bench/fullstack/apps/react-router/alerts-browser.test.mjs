// Run against this app's production server with ALERTS_BASE_URL set.
import assert from "node:assert/strict";
import test from "node:test";
import { chromium, expect } from "@playwright/test";

const base = process.env.ALERTS_BASE_URL;
assert.ok(base, "ALERTS_BASE_URL must identify the native server under test");
test("native browser forms persist alerts with and without JavaScript using their own cookie jar", { timeout: 180000 }, async (t) => {
  const browser = await chromium.launch({ headless: true, args: ["--renderer-process-limit=2"] });
  try {
    for (const javaScriptEnabled of [true, false]) for (const locale of ["en-US", "fr-FR", "de-DE"]) {
      await t.test(`${locale}, JavaScript ${javaScriptEnabled}`, async () => {
        const context = await browser.newContext({ javaScriptEnabled });
        const page = await context.newPage();
        const errors = [], posts = [], responses = [];
        page.on("pageerror", (error) => errors.push(error.message));
        page.on("request", (request) => {
          if (request.method() === "POST") posts.push({ url: request.url(), type: request.resourceType() });
        });
        page.on("response", async (response) => {
          if (response.request().method() === "POST") responses.push({ status: response.status(),
            url: response.url(), body: (await response.text().catch(() => "")).slice(0, 300) });
          if (response.request().method() === "POST" && response.status() >= 400)
            errors.push(`POST ${response.status()} ${response.url()}`);
        });
        try {
          const initial = await context.request.get(base + "/api/alerts");
          assert.equal(initial.status(), 200);
          assert.deepEqual(await initial.json(), []);
          await page.goto(base + `/marketplace/${locale}/item_1`);
          if (javaScriptEnabled) await page.waitForFunction(() =>
            window.__hydratedAt !== undefined || window.next?.router?.isReady === true, undefined, { timeout: 15000 });
          const form = page.locator(".marketplace__alert form");
          await form.locator('[name="email"]').fill("browser@example.test");
          await form.locator('[name="target_price"]').fill(locale === "en-US" ? "1234.50" : "1234,50");
          await form.locator('button[type="submit"]').click();
          await expect(page.locator(".marketplace__message")).toContainText("browser@example.test", { timeout: 15000 });
          const saved = await context.request.get(base + "/api/alerts");
          assert.equal(saved.status(), 200);
          const expected = [{ item_id: "item_1", email: "browser@example.test", target_minor: 123450 }];
          assert.deepEqual(await saved.json(), expected);
          assert.equal(posts.length, 1, JSON.stringify(posts));
          assert.equal(posts[0].type === "document", !javaScriptEnabled, JSON.stringify(posts));
          await form.locator('[name="email"]').fill("rejected@example.test");
          await form.locator('[name="target_price"]').fill("0");
          const previous = await page.locator(".marketplace__message").textContent();
          await form.locator('button[type="submit"]').click();
          await expect(page.locator(".marketplace__message")).not.toHaveText(previous, { timeout: 15000 });
          assert.deepEqual(await (await context.request.get(base + "/api/alerts")).json(), expected);
          assert.deepEqual(errors, []);
          const fresh = await browser.newContext();
          try { assert.deepEqual(await (await fresh.request.get(base + "/api/alerts")).json(), []); }
          finally { await fresh.close(); }
        } catch (error) {
          throw new Error(`${locale} JS=${javaScriptEnabled}: ${error.message}; probes=${JSON.stringify({ posts, responses, errors,
            readback: await (await context.request.get(base + "/api/alerts")).json().catch(() => null),
            message: await page.locator(".marketplace__message").textContent().catch(() => null) })}`, { cause: error });
        } finally { await context.close(); }
      });
    }
  } finally { await browser.close(); }
});

test("hydrated alerts keep their document without installing route discovery; Home replaces it", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true, args: ["--renderer-process-limit=2"] });
  try {
    const page = await browser.newPage();
    await page.addInitScript(() => {
      window.routeDiscoveryObservations = 0;
      const observe = MutationObserver.prototype.observe;
      MutationObserver.prototype.observe = function(target, options) {
        if (target === document.documentElement && options?.attributeFilter?.includes("data-discover"))
          ++window.routeDiscoveryObservations;
        return observe.call(this, target, options);
      };
    });
    const path = "/marketplace/en-US/item_1";
    await page.goto(base + path);
    await page.waitForFunction(() => window.__hydratedAt !== undefined);
    const document = await page.evaluateHandle(() => window.document);
    const form = page.locator(".marketplace__alert form");
    await form.locator('[name="email"]').fill("native-home@example.test");
    await form.locator('[name="target_price"]').fill("1.25");
    const [write] = await Promise.all([
      page.waitForResponse((r) => r.request().method() === "POST"),
      form.locator('button[type="submit"]').click(),
    ]);
    assert.equal(write.status(), 200);
    assert.equal(write.request().resourceType(), "fetch");
    assert.equal(new URL(write.url()).pathname, path + ".data");
    await expect(page.locator(".marketplace__message")).toContainText("native-home@example.test");
    assert.equal(await document.evaluate((node) => node === window.document), true);
    assert.deepEqual(await (await page.request.get(base + "/api/alerts")).json(),
      [{ item_id: "item_1", email: "native-home@example.test", target_minor: 125 }]);
    assert.equal(await page.evaluate(() => window.routeDiscoveryObservations), 0,
      "lazy discovery installed a document-wide mutation observer during the hydrated journey");
    await document.dispose();
    const [home] = await Promise.all([
      page.waitForResponse((r) => r.request().isNavigationRequest() && r.url() === base + "/?marketplace-cleanup=1"),
      page.getByRole("link", { name: "Card Market", exact: true }).click(),
    ]);
    assert.equal(home.status(), 200);
    assert.equal(home.request().resourceType(), "document");
    assert.doesNotMatch(await home.text(), /<script\b/i);
    await expect(page.locator("h1")).toHaveText("Popular items");
  } finally { await browser.close(); }
});
