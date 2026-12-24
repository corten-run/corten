// @ts-check
// The buttons that open a dialog or a popover with no script (`command`, `commandfor`: Invoker
// Commands), for a browser that does not have them yet: a module of its own, which the runtime
// imports only where `HTMLButtonElement` has no `commandForElement`, so any other browser never
// fetches it. Built into dist/commands.js and served beside the runtime, at
// `/corten/{version}/commands.js` (corten::runtime_routes). To go once every browser Corten runs in
// has them (docs/design.md#choice-command-fallback).
//
// It does the built-in commands, and sends the `command` event for them and for an app's own
// (`command="--name"`).

/** A popover's commands, as the `popovertargetaction` that does each. */
const POPOVER = new Map([["show-popover", "show"], ["hide-popover", "hide"], ["toggle-popover", "toggle"]]);

/**
 * A dialog's commands, each as the browser does it.
 * @type {Map<string, (dialog: HTMLDialogElement, value?: string) => void>}
 */
const DIALOG = new Map(Object.entries({
  "show-modal": (dialog) => {
    try {
      if (!dialog.open) dialog.showModal();
    } catch (error) {
      // One that is open as a popover: the browser's command does nothing there.
      if (/** @type {DOMException} */ (error).name !== "InvalidStateError") throw error;
    }
  },
  close: (dialog, value) => dialog.open && dialog.close(value),
  // `requestClose()` is newer than some browsers this runs in: a `cancel` the page may refuse, then
  // the close.
  "request-close": (dialog, value) => {
    if (!dialog.open) return;
    if (typeof dialog.requestClose === "function") dialog.requestClose(value);
    else if (dialog.dispatchEvent(new Event("cancel", { cancelable: true }))) dialog.close(value);
  },
}));

/** The buttons this module made a popover's own, so that it takes back only what it gave. @type {WeakSet<Element>} */
const bound = new WeakSet();

/** @param {Event} event */
function invoke(event) {
  const button = event.composedPath().find((el) => el instanceof HTMLButtonElement && (el.hasAttribute("commandfor") || bound.has(el)));
  if (!(button instanceof HTMLButtonElement)) return;
  const target = /** @type {Document | ShadowRoot} */ (button.getRootNode()).getElementById?.(button.getAttribute("commandfor") ?? "");
  const written = button.getAttribute("command") ?? "";
  const own = written.startsWith("--");
  const command = own ? written : written.toLowerCase();
  const action = POPOVER.get(command);
  // In a form only `type="button"` runs one.
  const runs = () => !button.matches(":disabled") && (!button.form || button.type === "button");
  // As a `CommandEvent`, which such a browser has no class for: its target may refuse the command.
  const asked = (/** @type {Element} */ on) => on.dispatchEvent(Object.assign(new Event("command", { cancelable: true }), { command, source: button }));
  // A popover's button becomes the platform's own (`popovertarget`), which every browser with
  // popovers has. So a press on it does not first dismiss the popover it is about to toggle, as
  // any other press outside does, and the browser runs it, by its own rules, after the click: a
  // refused command refuses the click.
  if (action && target?.popover) {
    bound.add(button);
    Object.assign(button, { popoverTargetElement: target, popoverTargetAction: action });
    if (event.type === "click" && runs() && !asked(target)) event.preventDefault();
    return;
  }
  // One that names no popover any more must not go on opening the last.
  if (bound.delete(button)) button.popoverTargetElement = null;
  const run = DIALOG.get(command);
  if (event.type !== "click" || !target || !(own || (run && target instanceof HTMLDialogElement))) return;
  // After every listener has had the click, one that stopped it included, as the browser runs a
  // command: a listener may prevent it.
  setTimeout(() => {
    if (event.defaultPrevented || !runs() || !target.isConnected) return;
    if (asked(target) && target.isConnected) run?.(/** @type {HTMLDialogElement} */ (target), button.getAttribute("value") ?? undefined);
  });
}

// On the window and as the event goes down, so no listener of the page's hides it, and a button a
// patch adds needs nothing. A pointer is over a button before it presses it.
for (const type of ["pointerover", "click"]) addEventListener(type, invoke, true);
