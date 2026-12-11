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
