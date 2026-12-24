// @ts-check
// The buttons that open a dialog or a popover with no script (`command`, `commandfor`: Invoker
// Commands), for a browser that does not have them yet: a module of its own, which the runtime
// imports only where `HTMLButtonElement` has no `commandForElement`, so any other browser never
// fetches it. Built into dist/commands.js and served beside the runtime, at
// `/corten/{version}/commands.js` (corten::runtime_routes). To go once every browser Corten runs in
// has them (docs/design.md#choice-command-fallback).
//
// It does the built-in commands. An app's own (`command="--name"`) and the `command` event are not
// made: a script that listens for them needs the browser's.

/** A popover's commands, as the `popovertargetaction` that does each. @type {Record<string, string>} */
const POPOVER = { "show-popover": "show", "hide-popover": "hide", "toggle-popover": "toggle" };

/**
 * A dialog's commands, each as the browser does it.
 * @type {Record<string, (dialog: HTMLDialogElement, value?: string) => void>}
 */
const DIALOG = {
  "show-modal": (dialog) => dialog.open || dialog.showModal(),
  close: (dialog, value) => dialog.open && dialog.close(value),
  // `requestClose()` is newer than some browsers this runs in: a `cancel` the page may refuse, then
  // the close.
  "request-close": (dialog, value) => {
    if (!dialog.open) return;
    if (typeof dialog.requestClose === "function") dialog.requestClose(value);
    else if (dialog.dispatchEvent(new Event("cancel", { cancelable: true }))) dialog.close(value);
  },
};

/** @param {Event} event */
function invoke(event) {
  const button = event.composedPath().find((el) => el instanceof HTMLButtonElement && el.hasAttribute("commandfor"));
  if (!(button instanceof HTMLButtonElement)) return;
  const target = /** @type {Document | ShadowRoot} */ (button.getRootNode()).getElementById?.(button.getAttribute("commandfor") ?? "");
  const command = (button.getAttribute("command") ?? "").toLowerCase();
  const action = POPOVER[command];
  // A popover's button becomes the platform's own (`popovertarget`), which every browser with
  // popovers has. So a press on it does not first dismiss the popover it is about to toggle, as
  // any other press outside does, and the browser runs it, by its own rules, after the click.
  if (action) {
    if (target?.popover) Object.assign(button, { popoverTargetElement: target, popoverTargetAction: action });
    return;
  }
  const run = DIALOG[command];
  if (event.type !== "click" || !run || !(target instanceof HTMLDialogElement)) return;
  // After every listener has had the click, one that stopped it included, as the browser runs a
  // command: a listener may prevent it. In a form only `type="button"` runs one.
  setTimeout(() => {
    if (event.defaultPrevented || button.matches(":disabled") || (button.form && button.type !== "button") || !target.isConnected) return;
    run(target, button.getAttribute("value") ?? undefined);
  });
}

// On the window and as the event goes down, so no listener of the page's hides it, and a button a
// patch adds needs nothing. A pointer is over a button before it presses it.
for (const type of ["pointerover", "click"]) addEventListener(type, invoke, true);
