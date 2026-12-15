// @ts-check
// HandlersOnly (smoke.rs): a count a handler keeps, on a page that loads the handlers runtime.
import { keep } from "corten";

/** @param {HTMLOutputElement} count */
export function bump(count) {
  const kept = keep(() => ({ n: 0 }));
  kept.n += 1;
  count.value = String(kept.n);
}
