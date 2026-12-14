// @ts-check
// WebKit bug 327212 made a plain <select> log the same CSP error as a real inline style.
// WebKit revisions 2370, 2388 and 2405 all report 27.2, but only 2370 reproduced it.
// Never set that line aside in the pinned build.

/** In the page: name the target as well as the directive for the Watchlist smoke. */
function reportOthers() {
  document.addEventListener(
    "securitypolicyviolation",
    (e) => {
      const t = e.target;
      console.error(`CSP violation: ${e.violatedDirective} ${e.blockedURI} on ${t instanceof Element ? t.nodeName : "the document"}`);
    },
    true,
  );
}

/**
 * Returns whether a console error is a known browser bug. None in the current builds.
 * @param {import("@playwright/test").Browser} browser
 * @param {(script: typeof reportOthers) => void} [register] a caller that owns context setup
 * @returns {(text: string) => boolean}
 */
export function browserBug(browser, register) {
  if (browser.browserType().name() === "webkit" && browser.version() === "27.2") register?.(reportOthers);
  return () => false;
}
