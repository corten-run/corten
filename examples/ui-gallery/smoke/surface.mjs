import { check } from "./helpers.mjs";

/** @typedef {import("@playwright/test").Page} Page */

/**
 * A bordered control has no fill of its own, so on a surface of another color than the page's (a
 * card, a dialog) it is that surface's color. The page is painted a color nothing else has, and no
 * control may show it.
 * @param {Page} gallery @param {Page} orders
 */
export async function surface(gallery, orders) {
  /** @param {Page} page @param {Record<string, string>} controls */
  const filled = (page, controls) =>
    page.evaluate((controls) => {
      const root = document.documentElement.style;
      const was = root.getPropertyValue("--background");
      root.setProperty("--background", "rgb(1, 2, 3)");
      const out = Object.entries(controls).flatMap(([name, selector]) => {
        const [element, pseudo] = selector.split("::");
        const el = document.querySelector(element);
        if (!el) return [`${name}: missing`];
        const fill = getComputedStyle(el, pseudo && `::${pseudo}`).backgroundColor;
        return fill === "rgba(0, 0, 0, 0)" ? [] : [`${name}: ${fill}`];
      });
      root.setProperty("--background", was);
      return out;
    }, controls);
  const wrong = [
    ...(await filled(gallery, {
      "outline button": "[class~='button__outline']",
      "stepper button": "[class~='stepper__stepper'] button",
      combobox: "[class~='combobox__combobox'] [role='combobox']",
      checkbox: "[class~='checkbox__checkbox'] > input:not([role='switch']):not(:checked)",
      radio: "[class~='radio-group__radio'] > input:not(:checked)",
      "step number": "nav[class*='steps__steps'] li:last-child > :is(a, span)::before",
      "menu button": "[class~='dropdown-menu__menu']:not([class~='dropdown-menu__icon']) [aria-haspopup='menu']",
    })),
    ...(await filled(orders, {
      select: "select[class~='select__select']",
      "current page": "[class~='pagination__page'][aria-current='page']",
    })),
  ];
  check("Kit surface: a bordered control has no fill, so it is its surface's color on a card", wrong.length === 0, wrong.join("; "));
}
