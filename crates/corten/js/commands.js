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

/** The buttons whose `popovertarget` this module set. @type {WeakSet<HTMLButtonElement>} */
const lent = new WeakSet();

/**
 * Makes a button the platform's own for a popover (`popovertarget`), or takes that back when there is
 * no action for it. A `popovertarget` in the page's markup is the page's, and stays: setting the
 * property, as here, leaves the attribute empty.
 * @param {HTMLButtonElement} button @param {HTMLElement | null} popover @param {string} [action]
 */
function lend(button, popover, action) {
  if (lent.has(button) ? button.getAttribute("popovertarget") : button.hasAttribute("popovertarget")) lent.delete(button);
  else if (action) {
    lent.add(button);
    Object.assign(button, { popoverTargetElement: popover, popoverTargetAction: action });
  } else if (lent.delete(button)) for (const name of ["popovertarget", "popovertargetaction"]) button.removeAttribute(name);
}

/**
 * What a button names now: the element, the command, and the `popovertargetaction` for it where that
 * is a popover. The method is the prototype's, since a form's control of that name hides the form's.
 * @param {HTMLButtonElement} button
 */
function named(button) {
  const written = button.getAttribute("command") ?? "";
  const command = written.startsWith("--") ? written : written.toLowerCase();
  const target = /** @type {Document | ShadowRoot} */ (button.getRootNode()).getElementById?.(button.getAttribute("commandfor") ?? "");
  const popover = target instanceof HTMLElement && Element.prototype.hasAttribute.call(target, "popover") ? target : null;
  return { command, target, popover, action: popover ? POPOVER.get(command) : undefined };
}

/** In a form only `type="button"` runs one. @param {HTMLButtonElement} button */
const runs = (button) => !button.matches(":disabled") && (!button.form || button.type === "button");

/** As a `CommandEvent`, which such a browser has no class for: its target may refuse the command. @param {Element} target @param {string} command @param {HTMLButtonElement} source */
const asked = (target, command, source) =>
  EventTarget.prototype.dispatchEvent.call(target, Object.assign(new Event("command", { cancelable: true }), { command, source }));

/** @param {Event} event */
function invoke(event) {
  const button = event.composedPath().find((el) => el instanceof HTMLButtonElement);
  if (!(button instanceof HTMLButtonElement)) return;
  const click = event.type === "click";
  const { command, popover, action } = named(button);
  // A popover's button becomes the platform's own, which every browser with popovers has. So a
  // press on it does not first dismiss the popover it is about to toggle, as any other press
  // outside does, and the browser runs it, by its own rules, after the click: a refused command
  // refuses the click.
  lend(button, popover, action);
  if (popover && action) {
    if (click && !event.defaultPrevented && runs(button) && !asked(popover, command, button)) event.preventDefault();
    return;
  }
  // After every listener has had the click, one that stopped it included, as the browser runs a
  // command: a listener may prevent it, or change what the button names.
  if (click) setTimeout(() => {
    const now = named(button);
    const { target } = now;
    if (event.defaultPrevented || !target || now.action || !runs(button)) return;
    const run = target instanceof HTMLDialogElement ? DIALOG.get(now.command) : undefined;
    // A popover's command for an element that is none is sent, and does nothing.
    if (!run && !now.command.startsWith("--") && !(POPOVER.has(now.command) && target instanceof HTMLElement)) return;
    if (asked(target, now.command, button) && target.isConnected) run?.(/** @type {HTMLDialogElement} */ (target), button.getAttribute("value") ?? undefined);
  });
}

// On the window and as the event goes down, so no listener of the page's hides it, and a button a
// patch adds needs nothing. A pointer is over a button before it presses it.
for (const type of ["pointerover", "click"]) addEventListener(type, invoke, true);
