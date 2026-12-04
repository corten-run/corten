// Run against the production server configured with both fixture sources.
import assert from "node:assert/strict";
import test from "node:test";
import { chromium, expect } from "@playwright/test";

const base = process.env.ALERTS_BASE_URL;
assert.ok(base, "ALERTS_BASE_URL must identify the native server under test");

test("ordinary Home hydrates and follows the timed item link in the same document", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    const gotoHydratedHome = async (path) => {
      const home = await page.goto(base + path);
      assert.equal(home.status(), 200);
      assert.match(await home.text(), /<script\b/i);
      await page.waitForFunction(() => typeof window.__hydratedAt === "number", undefined, { timeout: 10000 });
    };
    await gotoHydratedHome("/");
    const document = await page.evaluateHandle(() => window.document);
    await page.evaluate(() => document.querySelector('a[href="/items/item_5"]').click());
    await expect(page.locator("h1")).toHaveText("Card Name 5");
    await expect(page.locator("main tbody tr").first()).toBeVisible();
    assert.equal(await document.evaluate((node) => node === window.document), true);
    await gotoHydratedHome("/?marketplace-cleanup=1&extra=1");
  } finally { await browser.close(); }
});

test("Marketplace Home is an explicit script-free document navigation", { timeout: 30000 }, async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    await page.goto(base + "/marketplace/en-US/item_1");
    await page.waitForFunction(() => typeof window.__hydratedAt === "number", undefined, { timeout: 10000 });
    const [home] = await Promise.all([
      page.waitForResponse((r) => r.request().isNavigationRequest() && r.url() === base + "/?marketplace-cleanup=1", { timeout: 10000 }),
      page.getByRole("link", { name: "Card Market", exact: true }).click(),
    ]);
    assert.equal(home.status(), 200);
    assert.equal(home.request().resourceType(), "document");
    const body = await home.text();
    assert.equal(/<script\b/i.test(body), false, "cleanup HTML must not contain stream or hydration scripts");
    await expect(page.locator('link[rel="modulepreload"]')).toHaveCount(0);
    await expect(page.locator("h1")).toHaveText("Popular items");
    await expect(page.locator('a[href="/items/item_5"]')).toHaveText(/Card Name 5/);
  } finally { await browser.close(); }
});
