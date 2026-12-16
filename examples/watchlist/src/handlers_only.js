// @ts-check
// HandlersOnly (smoke.rs): a count a handler keeps, with a row per bump from a view and a typed
// event the page hears, on a page that loads the handlers runtime.
import { keep } from "corten";
import { HandlersBumped } from "corten/events";
import { HandlersRow, rows } from "corten/views";
import { twice } from "./handlers_twice.js";
/** @import { Holds } from "corten/views" */

/**
 * @param {HTMLOutputElement} count
 * @param {Holds<HandlersRow, HTMLUListElement>} list
 * @param {Holds<HandlersRow, HTMLTemplateElement>} row
 */
export function bump(count, list, row) {
  const kept = keep(() => ({ n: 0 }));
  // The other build of the runtime, which the smoke loads beside this page's (`cortenOther`): its
  // keep() is the running runtime's, so it gives the same state.
  const other = /** @type {{ cortenOther?: { keep: typeof keep } }} */ (globalThis).cortenOther;
  if (other) count.dataset.same = String(other.keep(() => ({ n: -1 })) === kept);
  kept.n += 1;
  count.value = String(kept.n);
  rows(list, HandlersRow, row).push([{ n: kept.n }]);
  count.dispatchEvent(new HandlersBumped({ n: kept.n }));
}

/** @param {HandlersBumped} event @param {HTMLOutputElement} heard */
export function heard(event, heard) {
  heard.value = String(twice(event.n));
}

/**
 * Puts a copy of the form in `sender` into `place`: its submit key is empty until it is sent.
 * @param {HTMLTemplateElement} sender @param {HTMLDivElement} place
 */
export function copy(sender, place) {
  place.replaceChildren(sender.content.cloneNode(true));
}
