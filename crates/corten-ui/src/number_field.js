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
  else if (event.key === "Home" && input.min !== "") step(input, input.min);
  else if (event.key === "End" && input.max !== "") step(input, input.max);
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
  decrease.disabled = off || (known && input.min !== "" && value <= Number(input.min));
  increase.disabled = off || (known && input.max !== "" && value >= Number(input.max));
}

/**
 * Adds native steps or selects an end; false when there is no accepted edit.
 * @param {HTMLInputElement} field @param {number | string} by
 */
function step(field, by) {
  if (field.disabled || field.readOnly) return false;
  const before = field.value;
  // A browser cannot restore the text of an unfinished edit such as "-".
  const input = !before && field.validity.badInput ? /** @type {HTMLInputElement} */ (field.cloneNode()) : field;
  const end = typeof by === "string" && by === input.max;
  const grid = end ? ordinaryEndGrid(input) : null;
  try {
    if (typeof by === "string") input.value = by;
    else if (by > 0) input.stepUp(by);
    else input.stepDown(-by);

    const native = fits(input, grid);
    // Outside a finer minimum keep the old admitted rounding. At End keep it even
    // when the raw maximum passes native validation: the handler can be stricter.
    const legacy = (!native || end || places(input.min || input.defaultValue) <= places(input.step)) && legacySpelling(input, grid);
    if (!native && !legacy) {
      // On the fractional-minimum grid, stepDown from a misaligned maximum lets
      // the engine find its own preceding step. An old valid spelling wins first.
      if (grid) input.stepDown();
      if (!fits(input, grid)) {
        if (input === field && input.value !== before) field.value = before;
        return false;
      }
    }
  } catch {
    if (input === field && input.value !== before) field.value = before;
    return false;
  }
  if (input.value === before) return false;
  pad(input);
  if (input.value === before) return false;
  if (input !== field) {
    field.value = "";
    field.value = input.value;
  }
  field.dispatchEvent(new Event("input", { bubbles: true }));
  field.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}

/** Ignore app errors that input events can clear. For an ordinary End, native tolerance
 * can admit an off-grid value, so also check the exact decimal grid.
 * @param {HTMLInputElement} input @param {ReturnType<typeof ordinaryEndGrid>} [grid] */
function fits(input, grid = null) {
  const v = input.validity;
  const text = input.value;
  if (!text || v.badInput || v.rangeUnderflow || v.rangeOverflow || v.stepMismatch) return false;
  if (!grid) return true;
  const point = decimalUnits(text, grid.scale);
  return point >= grid.base && point <= grid.cap && (point - grid.base) % grid.step === 0;
}

/** Keep the old formatter's spelling only if it passes the same checks as the native one.
 * @param {HTMLInputElement} input @param {ReturnType<typeof ordinaryEndGrid>} grid */
function legacySpelling(input, grid) {
  const value = input.value;
  const digits = (input.step.split(".")[1] ?? "").length;
  if (!value || digits > 100) return false;
  const rounded = Number(value).toFixed(digits);
  if (rounded === value) return false;
  input.value = rounded;
  if (fits(input, grid)) return true;
  input.value = value;
  return false;
}

/** @param {string} text */
function places(text) {
  return /\.(\d+)$/.exec(text)?.[1]?.length ?? 0;
}

/** Use exact integer arithmetic only for ordinary fixed hints on a finer-minimum grid.
 * @param {HTMLInputElement} input */
function ordinaryEndGrid(input) {
  const { min, max, step } = input;
  const scale = places(min);
  if (scale <= places(step) || /e/i.test(min + max + step) ||
      !(Math.max(Math.abs(Number(min)), Math.abs(Number(max)), Number(step)) < 10 ** (15 - scale))) return null;
  const base = decimalUnits(min, scale), cap = decimalUnits(max, scale, true), spacing = decimalUnits(step, scale);
  return spacing > 0 && cap >= base ? { scale, base, cap, step: spacing } : null;
}

/** Read bounded integer units from the spelling, not its binary float. The cap
 * may lie between units, so floor it; a candidate itself must be an exact unit.
 * A native step may spell its result with an exponent even on fixed hints.
 * @param {string} text @param {number} scale @param {boolean} [cap] */
function decimalUnits(text, scale, cap = false) {
  const match = /^(-?)(\d*)(?:\.(\d+))?(?:e([+-]?\d+))?$/i.exec(text);
  if (!match) return NaN;
  const [, minus, whole, fraction = "", exponent = "0"] = match;
  const digits = whole + fraction;
  const shift = scale + Number(exponent) - fraction.length;
  if (!digits || !Number.isSafeInteger(shift) || shift > 15) return NaN;
  const at = Math.max(0, digits.length + shift);
  const tail = shift < 0 && /[1-9]/.test(digits.slice(at));
  if (tail && !cap) return NaN;
  const units = Number(digits.slice(0, at) + "0".repeat(Math.max(0, shift)));
  if (!(units < 1e15)) return NaN; // Even a difference of two such values is exact.
  return minus ? -units - Number(tail) : units;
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
