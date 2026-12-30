// @ts-check
// ShelfPart (smoke.rs): the part a filter redrew is the page at an address of its own.

/**
 * Puts the part's address in place of the page's, so a reload or a copied link shows it.
 * @param {string} to @param {AbortSignal} signal
 */
export function address(to, signal) {
  if (signal.aborted) return; // the next page is here, with its own address
  // On the way to another page: changing the address now would cancel that. Once it has stopped, look
  // again after a turn, since the next link may be what stopped it.
  const leaving = window.navigation?.transition;
  if (leaving) leaving.finished.catch(() => setTimeout(() => address(to, signal)));
  else history.replaceState(history.state, "", to);
}
