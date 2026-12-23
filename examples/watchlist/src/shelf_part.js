// @ts-check
// ShelfPart (smoke.rs): the part a filter redrew is the page at an address of its own.

/** Puts the part's address in place of the page's, so a reload or a copied link shows it. @param {string} to */
export function address(to) {
  history.replaceState(history.state, "", to);
}
