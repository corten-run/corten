// @ts-check
// NumberField (number_field.rs). The input is a native number input, whose stepUp and stepDown
// already keep min, max and step; this adds the buttons, press and hold, Page Up and Page Down,
// Home and End, and decimal padding. A step sends `input` and `change` like typing does, and
// the input's own on:input (`sync`) then disables a button at its bound, as a form reset does.

import { keep } from "corten";

/** Milliseconds a button is held before it repeats, and between repeats. */
const HOLD = 400;
const REPEAT = 60;

/** The field's press and hold, and the button each pointer is pressing, by pointer id. */
const held = () => keep(() => ({ timer: 0, pressed: /** @type {Map<number, HTMLButtonElement>} */ (new Map()) }));

/**
 * When the field joins the page: the buttons match the value, after a form reset too (which
 * sends no `input`), and a hold ends wherever the pointer is released.
 * @param {HTMLButtonElement} decrease @param {HTMLInputElement} input @param {HTMLButtonElement} increase
 * @param {HTMLElement} root @param {AbortSignal} signal
 */
export function connect(decrease, input, increase, root, signal) {
  sync(decrease, input, increase, root);
  // `reset` comes before the form puts its values back.
  const form = input.form;
  if (form) {
    const add = form.addEventListener;
    (typeof add === "function" ? add : EventTarget.prototype.addEventListener).call(form, "reset", () => setTimeout(() => sync(decrease, input, increase, root)), { signal });
  }
  const s = held();
  /** @param {Event} event */
  const release = (event) => {
    clearTimeout(s.timer);
    if (!(event instanceof PointerEvent)) return s.pressed.clear(); // the window lost focus
    // Released on the button it pressed, a click follows, the press's own (`click` takes it);
    // released anywhere else, cancelled, or on a button now disabled (at a bound), none does.
    const button = s.pressed.get(event.pointerId);
    if (event.type !== "pointerup" || !button || button.disabled || !button.contains(/** @type {Node} */ (event.target))) {
      s.pressed.delete(event.pointerId);
    }
  };
  for (const type of ["pointerup", "pointercancel", "blur"]) addEventListener(type, release, { signal });
  signal.addEventListener("abort", () => clearTimeout(s.timer));
}

/**
 * Steps by `by` while the button is held.
 * @param {PointerEvent} event @param {HTMLButtonElement} button @param {HTMLInputElement} input @param {number} by
 */
export function press(event, button, input, by) {
  if (event.button !== 0 || button.disabled) return;
  // Keeps focus where it was (usually the input) and selects no text.
  event.preventDefault();
  const s = held();
  s.pressed.set(event.pointerId, button);
  /** @param {number} delay */
  const tick = (delay) => {
    if (step(input, by)) s.timer = setTimeout(() => tick(REPEAT), delay);
  };
  clearTimeout(s.timer);
  tick(HOLD);
}

/**
 * Enter or Space on a button, or an assistive technology's click; the click that ends a pointer's
 * press has stepped already, on the press. A key's click has `detail` 0, so it always steps.
 * @param {MouseEvent} event @param {HTMLButtonElement} button @param {HTMLInputElement} input @param {number} by
 */
export function click(event, button, input, by) {
  const { pressed } = held();
  const pointer = event.detail > 0 ? [...pressed].find(([, pressing]) => pressing === button)?.[0] : undefined;
  if (pointer === undefined) step(input, by);
  else pressed.delete(pointer);
}

/** @param {KeyboardEvent} event @param {HTMLInputElement} input @param {HTMLElement} root */
export function key(event, input, root) {
  // With no step there is none to add ten of (`stepUp` throws), and Home and End move the caret,
  // as in a text field, rather than go to an endpoint. The arrow keys stay the browser's:
  // they can land on a hinted end, even if the handler refuses it.
  if (input.step === "any") return;
  if (event.key === "PageUp") step(input, 10, /e/i.test(input.step) ? root.dataset.stepEnd : undefined);
  else if (event.key === "PageDown") step(input, -10);
  else if (event.key === "Home" && input.min !== "") step(input, "min");
  else if (event.key === "End" && input.max !== "") step(input, "max", root.dataset.stepEnd);
  else return;
  event.preventDefault();
}

/**
 * Disables each button at its bound, and both when there is no step to add.
 * @param {HTMLButtonElement} decrease @param {HTMLInputElement} input @param {HTMLButtonElement} increase
 * @param {HTMLElement} root
 */
export function sync(decrease, input, increase, root) {
  const value = input.valueAsNumber;
  const known = !Number.isNaN(value);
  const off = input.disabled || input.step === "any";
  decrease.disabled = off || (known && input.min !== "" && value <= Number(input.min));
  increase.disabled = off || (known && input.max !== "" && value >= Number(input.max));
  const drawn = !increase.disabled && known && root.dataset.stepEnd;
  if (drawn) {
    const last = endpoint(input, drawn)?.last;
    if (last && sameEnd(input.value, last)) increase.disabled = true;
  }
}

/** @param {HTMLInputElement} input @param {string} hint */
function endpoint(input, hint) {
  const [min, max, spacing, last, alias, pageFrom, aliasFrom] = hint.split(",");
  return min === input.min && max === input.max && spacing === input.step && last ? { last, alias, pageFrom, aliasFrom } : undefined;
}

/**
 * Adds native steps or selects an end; false when there is no accepted edit.
 * @param {HTMLInputElement} field @param {number | "min" | "max"} by @param {string} [drawn]
 */
function step(field, by, drawn) {
  if (field.disabled || field.readOnly) return false;
  const before = field.value;
  // A browser cannot restore the text of an unfinished edit such as "-".
  const input = !before && field.validity.badInput ? /** @type {HTMLInputElement} */ (field.cloneNode()) : field;
  const end = by === "max";
  const hint = drawn && endpoint(input, drawn);
  if (end && drawn && !hint) return false;
  const scientificStep = /e/i.test(input.step);
  const beforeValid = (hint || scientificStep || end || by === 10) && fits(input);
  try {
    if (hint && (end || (by === 10 && before !== "" && Number(before) >= Number(hint.pageFrom) && Number(before) <= Number(input.max)))) {
      const { last, alias } = hint;
      const cap = alias && (end || !hint.aliasFrom || Number(before) >= Number(hint.aliasFrom));
      input.value = cap ? input.max : last;
      if (cap && !fits(input)) input.value = last;
    } else if (typeof by === "string") {
      input.value = input[by];
      // On an ordinary native grid the cap may lie between points (0..1 by 0.3).
      // Step down from that cap, not from the draft. Don't replace a partial edit.
      if (end && !hint && input === field && !scientificStep && places(input.step) < 15 && input.validity.stepMismatch) input.stepDown();
    }
    else if (by > 0) input.stepUp(by);
    else input.stepDown(-by);

    const native = fits(input);
    const legacy = !hint && !scientificStep && (!native || end || places(input.min || input.defaultValue) <= places(input.step)) && legacySpelling(input);
    const backwards = by === 10 && hint && before !== "" && Number(input.value) < Number(before);
    if ((!native && !legacy) || backwards || (beforeValid && sameEnd(before, input.value, by !== 10))) {
      if (input === field && input.value !== before) field.value = before;
      return false;
    }
  } catch {
    if (input === field && input.value !== before) field.value = before;
    return false;
  }
  if (input.value === before) return false;
  if (!scientificStep) pad(input);
  if (input.value === before) return false;
  if (input !== field) {
    field.value = "";
    field.value = input.value;
  }
  field.dispatchEvent(new Event("input", { bubbles: true }));
  field.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}

/** Ignore app errors that input events can clear. @param {HTMLInputElement} input */
function fits(input) {
  const v = input.validity;
  return input.value !== "" && !v.badInput && !v.rangeUnderflow && !v.rangeOverflow && !v.stepMismatch;
}

/** Keep the old formatter's spelling only if it passes the same checks as the native one.
 * @param {HTMLInputElement} input */
function legacySpelling(input) {
  const value = input.value;
  const digits = (input.step.split(".")[1] ?? "").length;
  if (!value || digits > 100) return false;
  const rounded = Number(value).toFixed(digits);
  if (rounded === value) return false;
  input.value = rounded;
  if (fits(input)) return true;
  input.value = value;
  return false;
}

/** @param {string} text */
function places(text) {
  return /\.(\d+)$/.exec(text)?.[1]?.length ?? 0;
}

/** Compare alternative spellings of an endpoint or a native scientific step.
 * Within the fixed grid's range, two different decimals of at most 15 significant
 * digits cannot round to the same double. For longer spellings require the same coefficient.
 * The bound disables Increase for either zero; editing must preserve the sign the handler reads.
 * @param {string} before @param {string} end @param {boolean} signed */
function sameEnd(before, end, signed = false) {
  if (before === end) return true;
  const number = Number(end);
  const current = Number(before);
  if (signed ? !Object.is(current, number) : current !== number) return false;
  const digits = (/** @type {string} */ text) => (text.split(/[eE]/, 1)[0] ?? "").replace(/[-.]/g, "").replace(/^0+|0+$/g, "");
  const written = digits(before);
  if (number === 0) return written === "";
  const target = digits(end);
  return (written.length <= 15 && target.length <= 15) || written === target;
}

/** Pad an admitted fixed spelling; don't round away native digits or change its validity.
 * @param {HTMLInputElement} input */
function pad(input) {
  const value = input.value;
  if (/e/i.test(value)) return;
  const written = places(value);
  const digits = Math.max(places(input.min || input.defaultValue), places(input.step));
  if (written >= digits || digits > 100) return;
  const number = input.valueAsNumber;
  input.value = value + (written ? "" : ".") + "0".repeat(digits - written);
  if (!Object.is(input.valueAsNumber, number) || !fits(input)) input.value = value;
}
