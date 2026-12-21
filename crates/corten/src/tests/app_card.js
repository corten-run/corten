// @ts-check
// AppCard (mcp_apps.rs): a view's script, as a view's document holds it.
import { keep } from "corten";
import { context, openLink } from "corten/host";

/**
 * Says how many times the host's context arrived.
 * @param {HTMLHeadingElement} heading @param {HTMLParagraphElement} note @param {AbortSignal} signal
 */
export function show(heading, note, signal) {
  const held = keep(() => ({ seen: 0 }));
  heading.dataset.shown = "";
  context(
    ({ theme }) => {
      held.seen += 1;
      note.textContent = `${theme ?? "no theme"} (${held.seen})`;
    },
    { signal },
  );
}

/** Opens the item in the user's browser. @param {HTMLParagraphElement} note */
export async function open(note) {
  await openLink("/items/item_9").catch((error) => (note.textContent = String(error)));
}
