// @ts-check
// NumberField (number_field.rs). The input is a native number input, whose stepUp and stepDown
// already keep min, max and step; this adds the buttons, press and hold, Page Up and Page Down,
// Home and End, and the step's decimals. A step sends `input` and `change` like typing does, and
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
 * @param {AbortSignal} signal
 */
export function connect(decrease, input, increase, signal) {
  sync(decrease, input, increase);
  // `reset` comes before the form puts its values back.
  const form = input.form;
  if (form) {
    const add = form.addEventListener;
    (typeof add === "function" ? add : EventTarget.prototype.addEventListener).call(form, "reset", () => setTimeout(() => sync(decrease, input, increase)), { signal });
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

/** @param {KeyboardEvent} event @param {HTMLInputElement} input */
export function key(event, input) {
  // With no step there is none to add ten of (`stepUp` throws), and Home and End move the caret,
  // as in a text field, rather than go to an endpoint. The arrow keys stay the browser's:
  // they can land on a hinted end, even if the handler refuses it.
  if (input.step === "any") return;
  if (event.key === "PageUp" || event.key === "PageDown") step(input, event.key === "PageUp" ? 10 : -10);
  else if (event.key === "Home" && input.min !== "") set(input, input.min);
  else if (event.key === "End" && input.max !== "") set(input, input.max);
  else return;
  event.preventDefault();
}

/**
 * Disables each button at its bound, and both when there is no step to add.
 * @param {HTMLButtonElement} decrease @param {HTMLInputElement} input @param {HTMLButtonElement} increase
 */
export function sync(decrease, input, increase) {
  const value = input.valueAsNumber;
  const known = !Number.isNaN(value);
  const off = input.disabled || input.step === "any";
  if (input.hasAttribute("data-wide-integer")) {
    const n = whole(input.value), lo = whole(input.min), hi = whole(input.max);
    if (n !== undefined && lo !== undefined && hi !== undefined) {
      decrease.disabled = off || n <= lo;
      increase.disabled = off || n >= hi;
      return;
    }
  }
  decrease.disabled = off || (known && input.min !== "" && value <= Number(input.min));
  increase.disabled = off || (known && input.max !== "" && value >= Number(input.max));
}

/**
 * Adds `by` steps; false when the value did not change (at a bound, or disabled).
 * @param {HTMLInputElement} input @param {number} by
 */
function step(input, by) {
  if (input.disabled || input.readOnly) return false;
  const before = input.value;
  if (input.hasAttribute("data-wide-integer")) {
    const n = whole(before), lo = whole(input.min), hi = whole(input.max), stride = whole(input.step);
    if (n !== undefined && lo !== undefined && hi !== undefined && lo <= hi && stride !== undefined && stride > 0n) {
      if (n < lo) return by > 0 && selectWhole(input, before, n, lo);
      if (n > hi) return by < 0 && selectWhole(input, before, n, hi);
      // Like stepUp/stepDown, count the next grid point in this direction as the first step.
      const remainder = (n - lo) % stride;
      const target = n - remainder + BigInt(by) * stride + (by < 0 && remainder ? stride : 0n);
      return selectWhole(input, before, n, target < lo ? lo : target > hi ? hi : target);
    }
  }
  try {
    if (by > 0) input.stepUp(by);
    else input.stepDown(-by);
  } catch {
    return false; // step="any" has no step
  }
  return commit(input, before);
}

/** @param {HTMLInputElement} input @param {string} value */
function set(input, value) {
  if (input.disabled || input.readOnly) return;
  const before = input.value;
  if (input.hasAttribute("data-wide-integer")) {
    const bound = whole(value);
    if (bound !== undefined) return selectWhole(input, before, whole(before), bound);
  }
  input.value = value;
  commit(input, before);
}

/**
 * Shows the step's decimals and, when the value changed, tells the page as typing would.
 * @param {HTMLInputElement} input @param {string} before
 */
function commit(input, before) {
  if (input.value !== "" && input.step !== "any") {
    input.value = Number(input.value).toFixed((input.step.split(".")[1] ?? "").length);
  }
  return changed(input, before);
}

/** A native whole number as written, including decimal and exponent spellings. The point
 * can move at most 309 places into a finite number's significant digits.
 * @param {string} text */
function whole(text) {
  const m = /^(-?)(\d*)(?:\.(\d+))?(?:e([+-]?\d+))?$/i.exec(text);
  if (!m || !(m[2] || m[3])) return;
  const fraction = m[3] ?? "";
  const digits = (m[2] + fraction).replace(/^0+/, "");
  if (!digits) return 0n;
  const end = digits.length - fraction.length + Number(m[4] ?? 0);
  if (end < 1 || end > 309 || /[1-9]/.test(digits.slice(end))) return;
  return BigInt(m[1] + digits.slice(0, end).padEnd(end, "0"));
}

/** @param {HTMLInputElement} input @param {string} before @param {bigint | undefined} current @param {bigint} target */
function selectWhole(input, before, current, target) {
  if (current === target) return false;
  input.value = String(target);
  // Some engines reject an exact grid point at this magnitude. Don't strand a form
  // on that value or bypass the browser's check. App-supplied custom validity is separate.
  const v = input.validity;
  if (v.stepMismatch || v.rangeOverflow || v.rangeUnderflow) {
    input.value = before;
    return false;
  }
  return changed(input, before);
}

/** @param {HTMLInputElement} input @param {string} before */
function changed(input, before) {
  if (input.value === before) return false;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}
