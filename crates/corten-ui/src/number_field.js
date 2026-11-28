// @ts-check
// NumberField (number_field.rs). The input is a native number input, whose stepUp and stepDown
// already keep min, max and step; this adds the buttons, press and hold, Page Up and Page Down,
// Home and End, and decimal padding. A step sends `input` and `change` like typing does, and
// the input's own on:input (`sync`) then disables a button at its bound, as a form reset does.

import { keep } from "corten";

/** Milliseconds a button is held before it repeats, and between repeats. */
const HOLD = 400;
const REPEAT = 60;

/** Per field: its press and hold, and its step grid while the bounds stay the same. */
const held = () => keep(() => ({
  timer: 0, pressed: /** @type {Map<number, HTMLButtonElement>} */ (new Map()),
  grid: /** @type {{ base: string, max: string, step: string, end: ReturnType<typeof gridEnd> } | undefined} */ (undefined),
}));

/**
 * When the field joins the page: the buttons match the value, after a form reset too (which
 * sends no `input`), and a hold ends wherever the pointer is released.
 * @param {HTMLButtonElement} decrease @param {HTMLInputElement} input @param {HTMLButtonElement} increase
 * @param {AbortSignal} signal
 */
export function connect(decrease, input, increase, signal) {
  const s = held();
  const update = () => buttons(decrease, input, increase, s);
  update();
  // `reset` comes before the form puts its values back.
  const form = input.form;
  if (form) {
    const add = form.addEventListener;
    (typeof add === "function" ? add : EventTarget.prototype.addEventListener).call(form, "reset", () => setTimeout(update), { signal });
  }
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
    if (step(input, by, s)) s.timer = setTimeout(() => tick(REPEAT), delay);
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
  const s = held(), { pressed } = s;
  const pointer = event.detail > 0 ? [...pressed].find(([, pressing]) => pressing === button)?.[0] : undefined;
  if (pointer === undefined) step(input, by, s);
  else pressed.delete(pointer);
}

/** @param {KeyboardEvent} event @param {HTMLInputElement} input */
export function key(event, input) {
  // With no step there is none to add ten of (`stepUp` throws), and Home and End move the caret,
  // as in a text field, rather than go to an endpoint. The arrow keys stay the browser's:
  // they can land on a hinted end, even if the handler refuses it.
  if (input.step === "any") return;
  if (event.key === "PageUp" || event.key === "PageDown") step(input, event.key === "PageUp" ? 10 : -10, held());
  else if ((event.key === "Home" && input.min) || (event.key === "End" && input.max)) step(input, event.key, held());
  else return;
  event.preventDefault();
}

/**
 * Disables each button at its bound, and both when there is no step to add.
 * @param {HTMLButtonElement} decrease @param {HTMLInputElement} input @param {HTMLButtonElement} increase
 */
export function sync(decrease, input, increase) {
  buttons(decrease, input, increase, held());
}

/** @param {HTMLButtonElement} decrease @param {HTMLInputElement} input @param {HTMLButtonElement} increase @param {ReturnType<typeof held>} s */
function buttons(decrease, input, increase, s) {
  const value = input.valueAsNumber;
  const known = !Number.isNaN(value);
  const off = input.disabled || input.step === "any";
  decrease.disabled = off || (known && input.min !== "" && value <= Number(input.min));
  const end = !off && known && input.max && maximum(input, s);
  increase.disabled = off || (!!end && (compare(input.value, input.max) > 0 ||
    (compare(input.value, end.last) === 0 && fits(input))));
}

/**
 * Steps or goes to an endpoint; false when the value did not change.
 * @param {HTMLInputElement} field @param {number | "Home" | "End"} by @param {ReturnType<typeof held>} s
 */
function step(field, by, s) {
  if (field.disabled || field.readOnly) return false;
  const before = field.value;
  // An incomplete edit such as "-" reads as "". No assignment can restore it.
  const input = !before && field.validity.badInput ? /** @type {HTMLInputElement} */ (field.cloneNode()) : field;
  let target;
  try {
    if (by === "Home" || by === "End") {
      target = by === "Home" ? input.min : maximum(input, s)?.last;
    } else if (by > 0) {
      if (before && input.max && compare(before, input.max) > 0) return false;
      input.stepUp(by);
      const end = input.max && maximum(input, s);
      if (end && ((before && compare(before, end.previous) >= 0) || compare(input.value, end.last) >= 0)) {
        target = end.last;
      }
    } else input.stepDown(-by);
  } catch {
    return false; // step="any" has no step
  }
  if (!commit(input, before, target)) return false;
  if (input !== field) {
    // Clear the unfinished edit only after acceptance: WebKit can otherwise
    // keep refusing native form submission even with the new valid value.
    field.value = "";
    field.value = input.value;
  }
  field.dispatchEvent(new Event("input", { bubbles: true }));
  field.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}

/** @param {string} text */
function decimal(text) {
  // More than enough for every finite Rust number, including an f64 written out in full.
  // Bound both the integer conversion and the exponentiation for changed DOM attributes.
  if (text.length > 350) return;
  const m = /^(-?)(\d*)(?:\.(\d+))?(?:e([+-]?\d+))?$/i.exec(text);
  if (!m || !(m[2] || m[3]) || Math.abs(Number(m[4] || 0)) > 324) return;
  const fraction = m[3] || "";
  return { digits: BigInt(m[1] + (m[2] || "") + fraction), scale: fraction.length - Number(m[4] || 0) };
}

/** @param {NonNullable<ReturnType<typeof decimal>>} n @param {number} scale */
const units = (n, scale) => n.digits * 10n ** BigInt(scale - n.scale);

/** Compare spellings exactly even when they round to the same double. @param {string} a @param {string} b */
function compare(a, b) {
  if (a === b) return 0;
  const apart = Number(a) - Number(b);
  if (apart) return apart;
  const x = decimal(a), y = decimal(b);
  if (!x || !y) return NaN;
  const scale = Math.max(x.scale, y.scale);
  return Number(units(x, scale) - units(y, scale));
}

/** @param {string} base @param {string} max @param {string} step */
function gridEnd(base, max, step) {
  const b = decimal(base), m = decimal(max), s = decimal(step);
  if (!b || !m || !s || s.digits <= 0n) return;
  const scale = Math.max(0, b.scale, m.scale, s.scale);
  const limit = units(m, scale), stride = units(s, scale);
  const remainder = ((limit - units(b, scale)) % stride + stride) % stride;
  const last = limit - remainder;
  /** @param {bigint} n */
  const fixed = (n) => {
    if (!scale) return String(n);
    const digits = String(n < 0n ? -n : n).padStart(scale + 1, "0");
    const fraction = digits.slice(-scale).replace(/0+$/, "");
    return (n < 0n ? "-" : "") + digits.slice(0, -scale) + (fraction && "." + fraction);
  };
  return { last: remainder ? fixed(last) : max, previous: fixed(last - stride) };
}

/** @param {HTMLInputElement} input @param {ReturnType<typeof held>} s */
function maximum(input, s) {
  const base = input.min || input.defaultValue || "0", max = input.max, step = input.step || "1";
  if (!s.grid || s.grid.base !== base || s.grid.max !== max || s.grid.step !== step) {
    s.grid = { base, max, step, end: gridEnd(base, max, step) };
  }
  return s.grid.end;
}

/** @param {string} bound */
function decimals(bound) {
  return /\.(\d+)$/.exec(bound)?.[1]?.length ?? 0;
}

/** The number control's own constraints, not a message the app may clear on input. @param {HTMLInputElement} input */
function fits(input) {
  const v = input.validity;
  return input.value !== "" && !v.badInput && !v.rangeUnderflow && !v.rangeOverflow && !v.stepMismatch;
}

/**
 * Pads to the minimum and step's scale without rounding away any of the native value.
 * @param {HTMLInputElement} input @param {string} before @param {string} [target] decimal endpoint
 */
function commit(input, before, target) {
  if (target !== undefined) {
    const native = input.value;
    input.value = target;
    if (!fits(input)) input.value = native;
  }
  const value = input.value;
  if (value === before) return false;
  const places = Math.max(decimals(input.min), decimals(input.step));
  const number = input.valueAsNumber;
  if (!fits(input)) {
    // Even stepUp can write a spelling with stepMismatch. Try the same number
    // at the grid's precision; if the browser still refuses it, keep the draft.
    if (places <= 100 && Number.isFinite(number)) input.value = number.toFixed(places);
    if (!Object.is(input.valueAsNumber, number) || !fits(input)) {
      input.value = before;
      return false;
    }
  } else if (places > 0 && places <= 100 && !/[eE]/.test(value)) {
    const missing = places - decimals(value);
    if (missing > 0) {
      input.value = value + (value.includes(".") ? "" : ".") + "0".repeat(missing);
      // Keep the native spelling if padding changes how the browser reads it.
      if (!Object.is(input.valueAsNumber, number) || !fits(input)) input.value = value;
    }
  }
  return input.value !== before;
}
