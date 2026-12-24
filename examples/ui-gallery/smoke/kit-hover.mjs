import { base, check, engine, skip } from "./helpers.mjs";

/** @typedef {import("@playwright/test").Locator} Locator */

/** What a hover look changes, once the control's transitions are over. @param {Locator} control */
const look = (control) =>
  control.evaluate(async (el) => {
    await new Promise(requestAnimationFrame);
    await Promise.all(el.getAnimations().map((a) => a.finished.catch(() => {})));
    const { backgroundColor, color, borderTopColor } = getComputedStyle(el);
    return `${backgroundColor} ${color} ${borderTopColor}`;
  });

/** The page with a toast that says a publish failed. @param {import("@playwright/test").BrowserContext} context */
async function failedPublish(context) {
  const page = await context.newPage();
  await page.goto(`${base}/`);
  await page.getByRole("button", { name: "Publish", exact: true }).click();
  await page.waitForSelector("#ui-toast[data-failed]");
  return page;
}

const OUTLINE = "button[commandfor='sales'][class*='button__outline']";
const TOAST = "[role='status']:has(> #ui-toast) + button";

/** A kit control's hover look is a mouse's: a touch screen keeps `:hover` on the last thing tapped. */
export async function kitHover(browser) {
  const name = "Kit hover: a tap leaves no hover look on a control";
  const touch = await failedPublish(await browser.newContext({
    viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: engine !== "firefox",
  }));
  if (await touch.evaluate(() => matchMedia("(hover: none)").matches)) {
    // The taps do nothing else: no dialog, menu or tab opens over the next control.
    await touch.evaluate(() => addEventListener("click", (event) => { event.preventDefault(); event.stopImmediatePropagation(); }, true));
    const taps = [];
    for (const selector of [TOAST, OUTLINE, "[role='tab'][aria-selected='false']", "[aria-haspopup='menu']"]) {
      const control = touch.locator(selector).first();
      const before = await look(control);
      await control.tap();
      taps.push({ selector, before, after: await look(control), hovered: await control.evaluate((el) => el.matches(":hover")) });
    }
    check(name, taps.every((t) => t.before === t.after && (t.hovered || engine !== "chromium")), JSON.stringify(taps));
  } else if (engine === "chromium") {
    check(name, false, "its touch context no longer reports (hover: none), so nothing here tests a tap");
  } else {
    skip(name, "its touch context does not report (hover: none)");
  }
  await touch.context().close();

  const mouse = await failedPublish(await browser.newContext({ viewport: { width: 1280, height: 900 } }));
  const looks = [];
  for (const selector of [OUTLINE, TOAST]) {
    const control = mouse.locator(selector);
    const before = await look(control);
    await control.hover();
    looks.push({ selector, before, after: await look(control) });
  }
  // The hover look of a toast's button, by its tokens: its failure colors give way to it.
  const [, toast] = looks;
  const tokens = await mouse.locator(TOAST).evaluate((el) => {
    const probe = el.parentElement?.appendChild(document.createElement("span"));
    if (!probe) return "";
    probe.style.cssText = "background: var(--accent); color: var(--foreground); border: 1px solid var(--border)";
    const { backgroundColor, color, borderTopColor } = getComputedStyle(probe);
    probe.remove();
    return `${backgroundColor} ${color} ${borderTopColor}`;
  });
  check("Kit hover: a mouse gets the hover look, a failed toast's button included", looks.every((l) => l.before !== l.after) && toast?.after === tokens, JSON.stringify({ looks, tokens }));
  await mouse.context().close();
}
