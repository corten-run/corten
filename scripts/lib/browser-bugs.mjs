// @ts-check
// Console errors a browser logs for its own bug, not for anything the page did. Each is set aside
// only in the build known to have it, so a later build is checked afresh. None is set aside in the
// pinned builds: WebKit bug 327212 (a plain `<select>` logging a CSP style error) reproduced in
// WebKit 27.2 revision 2370 (Playwright 1.64) but not in revisions 2388, 2405 or 2413, which report the
// same version. The error a resource a network change aborted logs is the network's, not a
// browser bug: `steady`'s `quiet` (scripts/lib/steady.mjs) keeps it from every page's listeners.

/**
 * Returns whether a console error is a known bug of this browser rather than the page's.
 * @param {import("@playwright/test").Browser} _browser
 * @returns {(text: string) => boolean}
 */
export function browserBug(_browser) {
  return () => false;
}
