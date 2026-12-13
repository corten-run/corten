import { expect } from "@playwright/test";
import { comparePage, snapshotPage } from "../marketplace/check.mjs";
import { labels } from "../marketplace/records.mjs";

export function watchPage(page, base, missing) {
  let failure, invalid = false;
  const local = request => new URL(request.url()).origin === base;
  page.on("pageerror", error => { failure ??= `Page error: ${error.name}`; });
  page.on("requestfailed", request => {
    if (local(request)) failure ??= `Failed ${request.method()} ${request.resourceType()} request`;
  });
  page.on("response", response => {
    const request = response.request(), status = response.status();
    if (!local(request)) return;
    if (request.isNavigationRequest() && response.url() === base + missing && status === 404) return;
    if (invalid && request.method() === "POST" && [400, 422].includes(status)) return;
    if (status >= 400 || (request.isNavigationRequest() && status < 300 && status !== 200))
      failure ??= `HTTP ${status} on ${request.method()} ${request.resourceType()}`;
  });
  return {
    get failure() { return failure; },
    invalidForm(value) { invalid = value; },
    check() { if (failure) throw Error(failure); },
  };
}

async function journey(page, base, profile, records) {
  const { locale, key } = profile;
  const path = id => `/marketplace/${locale}/${id}`;
  const monitor = watchPage(page, base, path("item_missing"));
  let step;
  async function visit(id, status = 200) {
    const response = await page.goto(base + path(id));
    if (page.url() !== base + path(id)) throw Error("Unexpected destination");
    if (response?.status() !== status) throw Error(`Expected HTTP ${status}, got ${response?.status() ?? "no response"}`);
  }
  async function item(id, options = {}) {
    await page.waitForURL(url => url.origin === base && url.pathname === path(id));
    // A client router can commit its URL before replacing the visible listings.
    await expect(async () => {
      comparePage(await page.evaluate(snapshotPage), records[id], locale, options);
    }).toPass({ timeout: 15000 });
    monitor.check();
  }
  try {
    step = "Open first item";
    await visit("item_1");
    await page.waitForLoadState("networkidle");
    await item("item_1");

    step = "Follow related item";
    await page.locator(`.marketplace__contents a[href="${path("item_2")}"]`).first().click();
    await item("item_2");

    const seller = "Alice";
    const listings = page.locator(".marketplace__listings form");
    for (const sort of ["asc", "desc"]) {
      step = sort === "asc" ? "Filter listings" : "Sort listings";
      await listings.locator('[name="seller"]').fill(seller);
      await listings.locator('[name="sort"]').selectOption(sort);
      await listings.locator('[type="submit"]').click();
      await item("item_2", { seller, sort });
    }
    step = "Show all offers";
    await page.locator(".marketplace__more").click();
    await item("item_2", { seller, sort: "desc", all: true });

    step = "Reset item";
    await visit("item_2");
    await page.waitForLoadState("networkidle");
    await item("item_2");

    const email = `browser-${key}@example.test`;
    const price = locale === "en-US" ? "1.25" : "1,25";
    const money = new Intl.NumberFormat(locale, { style: "currency", currency: "USD" }).format(1.25);
    const text = labels[locale];
    const success = text.alert_set.replace("{email}", email).replace("{title}", records.item_2.title).replace("{price}", money);
    const form = page.locator(".marketplace__alert form");
    for (const [action, address, target, message] of [
      ["Save alert", email, price, success],
      ["Reject invalid email", "invalid-email", price, text.invalid_email],
      ["Reject invalid price", email, "0", text.invalid_price],
    ]) {
      step = action;
      await form.locator('[name="email"]').fill(address);
      await form.locator('[name="target_price"]').fill(target);
      // Exercise server validation even when HTML email validation would stop submission.
      if (address !== email) await form.evaluate(element => { element.noValidate = true; });
      monitor.invalidForm(message !== success);
      await form.locator('[type="submit"]').click();
      await item("item_2", { message });
      monitor.invalidForm(false);
    }

    step = "Missing item";
    await visit("item_missing", 404);
    await expect(page.locator("article.marketplace")).toHaveCount(0);
    const missing = /^(?:(?:page |item |record )?not found|404(?::? not found)?|this page could not be found\.)$/i;
    await page.getByText(missing).filter({ visible: true }).first().waitFor();
    monitor.check();

    step = "Return to first item";
    await visit("item_1");
    await item("item_1");
    await page.waitForLoadState("networkidle");
    step = "Follow Home";
    await page.locator('header a[href="/"], header a[href^="/?"]').first().click();
    await page.waitForURL(url => url.origin === base && url.pathname === "/");
    await page.locator("h1, main a").filter({ hasText: /^(Popular items|Card Market)$/ }).first().waitFor();
    await expect(page.locator("article.marketplace")).toHaveCount(0);
    await page.waitForLoadState("networkidle");
    monitor.check();
  } catch (error) {
    const reason = /^(Expected HTTP|Unexpected destination)/.test(error.message) ? error.message
      : "expected page or action result not visible";
    throw Error(`${step}: ${monitor.failure ?? reason}`);
  }
}

export async function runJourney(browser, base, profile, records) {
  const viewport = profile.device === "mobile" ? { width: 390, height: 844 } : { width: 1440, height: 1000 };
  const context = await browser.newContext({ viewport, javaScriptEnabled: profile.js, serviceWorkers: "block", reducedMotion: "reduce" });
  context.setDefaultTimeout(15000);
  try {
    await journey(await context.newPage(), base, profile, records);
  } finally {
    await context.close();
  }
}
