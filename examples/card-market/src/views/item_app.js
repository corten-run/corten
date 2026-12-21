// @ts-check
// ItemApp (item_app.rs): fills the view from the result of the `items.get` call the host shows it
// for, in the host's theme, and sets a price alert by calling `alerts.create` through the host.
import { keep } from "corten";
import { call, context, shown } from "corten/host";
import { ListingLine, rows } from "corten/views";
/** @import { Holds } from "corten/views" */

/** What the view keeps: the item it shows, for the alert. */
const held = () => keep(() => ({ id: "" }));

/**
 * Shows the item once its tool's result arrives, in the host's theme.
 * @param {HTMLHeadingElement} title @param {Holds<ListingLine, HTMLTableSectionElement>} body
 * @param {Holds<ListingLine, HTMLTemplateElement>} row @param {HTMLParagraphElement} message
 * @param {AbortSignal} signal
 */
export function show(title, body, row, message, signal) {
  const s = held();
  const list = rows(body, ListingLine, row);
  shown(
    "items.get",
    {
      result(item) {
        s.id = item.id;
        title.textContent = item.title;
        list.replace(item.listings.map(({ id, seller, condition, price }) => ({ id, seller, condition, price })));
      },
      failed(text) {
        message.textContent = text;
      },
      cancelled(reason) {
        message.textContent = reason;
      },
    },
    { signal },
  );
  context(
    ({ theme }) => {
      if (theme) document.documentElement.dataset.theme = theme;
    },
    { signal },
  );
}

/**
 * Sets a price alert on the item shown: the server's `alerts.create` tool, called through the host.
 * @param {HTMLInputElement} email @param {HTMLInputElement} below @param {HTMLParagraphElement} message
 */
export async function alert(email, below, message) {
  try {
    const set = await call("alerts.create", { id: held().id, email: email.value, target_price: below.value });
    message.textContent = set.message;
  } catch (error) {
    message.textContent = error instanceof Error ? error.message : String(error);
  }
}
