// @ts-check
// A module beside handlers_only.js that imports nothing from Corten: a page that loads the
// handlers runtime reaches it by the same relative URL as any other page.

/** @param {number} n */
export function twice(n) {
  return n * 2;
}
