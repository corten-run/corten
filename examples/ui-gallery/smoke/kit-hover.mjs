import { base, check, engine, skip } from "./helpers.mjs";

const styleOf = (/** @type {Element} */ el) => {
  const style = getComputedStyle(el);
  return {
    background: style.backgroundColor,
    color: style.color,
    border: style.borderTopColor,
    textDecoration: style.textDecorationLine,
  };
};

const sameStyle = (a, b) => Object.keys(a).every((key) => a[key] === b[key]);

/** @param {import("@playwright/test").Page} page @param {string} selector */
async function waitForHoverSettled(page, selector) {
  return page.waitForFunction(
    (s) => {
      const el = document.querySelector(s);
      return el && !el.getAnimations().some((animation) => animation.playState === "running");
    },
    selector,
    { timeout: 2000 },
  ).then(() => true, () => false);
}

export async function kitHover(browser) {
  const touchOptions = { viewport: { width: 390, height: 844 }, hasTouch: true };
  if (engine !== "firefox") touchOptions.isMobile = true;
  const touch = await (await browser.newContext(touchOptions)).newPage();
  await touch.goto(`${base}/`);
  const hoverNone = await touch.evaluate(() => matchMedia("(hover: none)").matches);
  const touchName = "Kit hover: a touch tap does not leave hover styling on kit controls";
  if (!hoverNone && engine === "chromium") {
    check(touchName, false, "Chromium's touch context no longer reports (hover: none), so nothing here tests a tap");
    await touch.context().close();
  } else if (!hoverNone) {
    skip(touchName, `${engine} does not report (hover: none) for its touch context`);
    await touch.context().close();
  } else {
    await touch.getByRole("button", { name: "Publish", exact: true }).click();
    await touch.waitForFunction(() => document.querySelector("#ui-toast[data-failed]"), null, { timeout: 5000 });
    const probes = await touch.evaluate(() => {
      const fixture = document.createElement("div");
      fixture.id = "kit-hover-probes";
      fixture.style.cssText = "display: grid; gap: 1rem; position: fixed; inset: 1rem auto auto 1rem; z-index: 1000;";
      const add = (el, name) => {
        if (!el) return null;
        el.removeAttribute("id");
        el.removeAttribute("data-ref");
        el.removeAttribute("data-on");
        el.removeAttribute("command");
        el.removeAttribute("commandfor");
        el.removeAttribute("href");
        el.setAttribute("data-hover-probe", name);
        fixture.append(el);
        return `[data-hover-probe="${name}"]`;
      };
      const outline = /** @type {HTMLElement | null} */ (document.querySelector("button[class*='button__outline']"))?.cloneNode(true);
      const tab = /** @type {HTMLElement | null} */ (document.querySelector('[role="tab"][aria-selected="false"]'))?.cloneNode(true);
      const trigger = /** @type {HTMLElement | null} */ (document.querySelector('[aria-haspopup="menu"]'))?.cloneNode(true);
      const menuClass = "menu";
      let menuTrigger = null;
      if (trigger && menuClass) {
        const menu = document.createElement("div");
        menu.className = menuClass;
        trigger.removeAttribute("id");
        trigger.removeAttribute("data-ref");
        trigger.removeAttribute("data-on");
        trigger.removeAttribute("aria-expanded");
        trigger.setAttribute("data-hover-probe", "menu");
        menu.append(trigger);
        fixture.append(menu);
        menuTrigger = '[data-hover-probe="menu"]';
      }
      let tabChoice = null;
      if (tab) {
        const tabs = document.querySelector('[role="tab"]')?.closest("[class*='tabs__tabs']");
        const tabList = document.querySelector('[role="tab"]')?.parentElement?.cloneNode(false);
        const tabHost = tabs?.cloneNode(false);
        if (tabList && tabHost) {
          tab.removeAttribute("id");
          tab.removeAttribute("data-ref");
          tab.removeAttribute("data-on");
          tab.removeAttribute("href");
          tab.removeAttribute("aria-controls");
          tab.setAttribute("data-hover-probe", "tab");
          tabList.append(tab);
          tabHost.append(tabList);
          fixture.append(tabHost);
          tabChoice = '[data-hover-probe="tab"]';
        }
      }
      const toast = document.querySelector("#ui-toast[data-failed]")?.closest('[role="status"]')?.parentElement?.cloneNode(true);
      const toastRoot = document.querySelector("[class*='toasts__toasts']");
      const names = [add(outline, "outline"), tabChoice, menuTrigger];
      if (toast && toastRoot) {
        toast.querySelectorAll("[id], [data-ref], [data-on], [command], [commandfor]").forEach((el) => {
          el.removeAttribute("id");
          el.removeAttribute("data-ref");
          el.removeAttribute("data-on");
          el.removeAttribute("command");
          el.removeAttribute("commandfor");
        });
        toast.querySelector("#ui-toast")?.removeAttribute("id");
        toastRoot.append(toast);
        const button = toast.querySelector('[role="status"] + button');
        if (button) button.setAttribute("data-hover-probe", "toast");
        names.push(button ? '[data-hover-probe="toast"]' : null);
      }
      document.body.append(fixture);
      return names.filter(Boolean);
    });
    const touchResults = [];
    for (const selector of probes) {
      const control = touch.locator(selector);
      const before = await control.evaluate(styleOf);
      const point = await control.evaluate((el) => {
        const box = el.getBoundingClientRect();
        return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
      });
      await touch.touchscreen.tap(point.x, point.y);
      const settled = await waitForHoverSettled(touch, selector);
      const after = await control.evaluate(styleOf);
      touchResults.push({ selector, settled, same: sameStyle(before, after), before, after });
    }
    check(touchName, touchResults.length === 4 && touchResults.every((result) => result.settled && result.same), JSON.stringify(touchResults));
    await touch.context().close();
  }

  const mouse = await (await browser.newContext({ viewport: { width: 1280, height: 900 } })).newPage();
  await mouse.goto(`${base}/`);
  const outline = mouse.locator("button[commandfor='sales'][class*='button__outline']");
  const outlineCount = await outline.count();
  const outlineBefore = await outline.evaluate(styleOf);
  await outline.hover();
  await waitForHoverSettled(mouse, "button[commandfor][class*='button__outline']");
  const outlineAfter = await outline.evaluate(styleOf);
  check("Kit hover: a mouse still gets an outline Button's hover look", outlineCount === 1 && outlineAfter.background !== outlineBefore.background, JSON.stringify({ outlineBefore, outlineAfter }));

  await mouse.getByRole("button", { name: "Publish", exact: true }).click();
  await mouse.waitForFunction(() => document.querySelector("#ui-toast[data-failed]"), null, { timeout: 5000 });
  const failedBefore = await mouse.evaluate(() => {
    const button = document.querySelector('[role="status"] + button');
    if (!button) return null;
    button.setAttribute("data-hover-probe", "mouse-failed");
    const style = getComputedStyle(button);
    const parent = getComputedStyle(button.previousElementSibling);
    const rect = button.getBoundingClientRect();
    return {
      background: style.backgroundColor,
      color: style.color,
      border: style.borderTopColor,
      failureColor: parent.color,
      transparent: style.backgroundColor === "rgba(0, 0, 0, 0)",
      point: { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 },
    };
  });
  if (failedBefore) await mouse.mouse.move(failedBefore.point.x, failedBefore.point.y);
  await waitForHoverSettled(mouse, '[data-hover-probe="mouse-failed"]');
  const failedAfter = await mouse.evaluate(() => {
    const button = document.querySelector('[data-hover-probe="mouse-failed"]');
    if (!button) return null;
    const style = getComputedStyle(button);
    const probe = document.createElement("span");
    probe.style.color = "var(--foreground)";
    document.body.append(probe);
    const foreground = getComputedStyle(probe).color;
    probe.style.color = "var(--border)";
    const border = getComputedStyle(probe).color;
    probe.style.color = "var(--accent)";
    const accent = getComputedStyle(probe).color;
    probe.remove();
    return { background: style.backgroundColor, color: style.color, border: style.borderTopColor, foreground, hoverBorder: border, accent };
  });
  check(
    "Kit hover: a failed toast button keeps its failure look until a mouse hovers it, then uses the current hover look",
    failedBefore !== null && failedAfter !== null && failedBefore.color === failedBefore.failureColor && failedBefore.border === failedBefore.failureColor && failedBefore.transparent &&
      failedAfter.color === failedAfter.foreground && failedAfter.border === failedAfter.hoverBorder && failedAfter.background === failedAfter.accent,
    JSON.stringify({ failedBefore, failedAfter }),
  );
  await mouse.context().close();
}
