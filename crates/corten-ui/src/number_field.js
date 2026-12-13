// @ts-check
// NumberField's keys and buttons share one decimal grid. Without this module
// the input has the same native bounds and step as a plain number input.

import { keep } from "corten";

/** Milliseconds a button is held before it repeats, and between repeats. */
const HOLD = 400;
const REPEAT = 60;

/** The field's press and hold, and the button each pointer is pressing, by pointer id. */
const held = () => keep(() => ({ timer: 0, pressed: /** @type {Map<number, HTMLButtonElement>} */ (new Map()) }));

/** @param {Map<HTMLInputElement, boolean>} inputs @returns {[HTMLInputElement | undefined, boolean]} */
const field = inputs => inputs.entries().next().value ?? [undefined, false];

/**
 * When the field joins the page: the buttons match the value, after a form reset too (which
 * sends no `input`), and a hold ends wherever the pointer is released.
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 * @param {AbortSignal} signal
 */
export function connect(decrease, inputs, increase, signal) {
  const [input] = field(inputs);
  if (!input) return;
  original.set(input, hints(input));
  sync(decrease, inputs, increase);
  // `reset` comes before the form puts its values back.
  const form = input.form;
  if (form) {
    const add = form.addEventListener;
    (typeof add === "function" ? add : EventTarget.prototype.addEventListener).call(form, "reset", event => {
      // A step after reset() can select even the same value again before the timer runs.
      const selection = selected.get(input);
      setTimeout(() => {
        if (event.defaultPrevented) return;
        if (selection && selected.get(input) === selection) restore(input);
        sync(decrease, inputs, increase);
      });
    }, { signal });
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
 * @param {PointerEvent} event @param {HTMLButtonElement} button @param {Map<HTMLInputElement, boolean>} inputs @param {number} by
 */
export function press(event, button, inputs, by) {
  const [input] = field(inputs);
  if (!input || event.button !== 0 || button.disabled) return;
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
 * @param {MouseEvent} event @param {HTMLButtonElement} button @param {Map<HTMLInputElement, boolean>} inputs @param {number} by
 */
export function click(event, button, inputs, by) {
  const [input] = field(inputs);
  if (!input) return;
  const { pressed } = held();
  const pointer = event.detail > 0 ? [...pressed].find(([, pressing]) => pressing === button)?.[0] : undefined;
  if (pointer === undefined) step(input, by);
  else pressed.delete(pointer);
}

/** @param {KeyboardEvent} event @param {Map<HTMLInputElement, boolean>} inputs */
export function key(event, inputs) {
  const [input] = field(inputs);
  if (!input || event.defaultPrevented) return;
  let by;
  switch (event.key) {
    case "ArrowUp": by = 1; break;
    case "ArrowDown": by = -1; break;
    case "PageUp": by = 10; break;
    case "PageDown": by = -10; break;
    case "Home": by = -Infinity; break;
    case "End": by = Infinity; break;
    default: return;
  }
  const attrs = editable(input);
  if (!attrs) return;
  event.preventDefault();
  step(input, by, attrs);
}

/** @typedef {{min: string, max: string, step: string}} Hints */
/** @type {WeakMap<HTMLInputElement, Hints>} */
const original = new WeakMap();
/** @type {WeakMap<HTMLInputElement, {value: string, before: Hints, after: Hints}>} */
const selected = new WeakMap();

const names = /** @type {const} */ (["min", "max", "step"]);
/** @param {HTMLInputElement} input */
const hints = input => ({ min: input.min, max: input.max, step: input.step });
/** @param {Hints} a @param {Hints} b */
const matches = (a, b) => names.every(name => a[name] === b[name]);

/** Only undo overrides the widget made and the app hasn't since changed.
 * @param {HTMLInputElement} input */
function restore(input) {
  const saved = selected.get(input);
  if (!saved) return;
  selected.delete(input);
  for (const name of names) {
    if (saved.before[name] !== saved.after[name] && input[name] === saved.after[name]) input[name] = saved.before[name];
  }
}

/** @param {HTMLInputElement} input */
function editable(input) {
  const saved = selected.get(input);
  if (saved && (saved.value !== input.value || !matches(input, saved.after))) restore(input);
  const attrs = selected.get(input)?.before ?? input;
  if (!input.matches(":disabled") && !input.readOnly && attrs.step !== "any") return attrs;
}

/**
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 */
export function sync(decrease, inputs, increase) {
  const [input] = field(inputs);
  if (!input) return;
  const grid = decimalGrid(input);
  decrease.disabled = !grid || target(grid, -1) === undefined;
  increase.disabled = !grid || target(grid, 1) === undefined;
}

/** @param {HTMLInputElement} input @param {Hints} [attrs] */
function decimalGrid(input, attrs = editable(input)) {
  if (!attrs || input.validity.badInput) return;
  const { min, max, step } = attrs;
  const drawn = original.get(input);
  // A page can change the native attributes. Never reuse an endpoint
  // computed for a different grid.
  const bound = drawn && matches(attrs, drawn);
  const end = bound ? input.dataset.gridLast : undefined;
  const places = Math.max(0, scale(min), scale(step));
  if (places > 324) return;
  const lo = position(min, places)?.floor, stride = position(step, places)?.floor;
  const hi = position(end ?? max, places)?.floor;
  const draft = position(input.value || "0", places);
  if (lo === undefined || hi === undefined || hi < lo || !stride || stride < 0n || !draft) return;
  const last = hi - (hi - lo) % stride;
  const read = input.hasAttribute("data-grid-f32") ? binary32 : Number;
  return { lo, last, stride, places, read, draft, value: input.value, float: end !== undefined, bound };
}

/** A decimal can round to a binary32 midpoint in binary64. Only there
 * can a second rounding disagree with the handler's direct f32 read.
 * @param {string} text */
function binary32(text) {
  const n = Number(text);
  const rounded = Math.fround(n);
  if (n === rounded || Math.abs(n) >= 2 ** 128) return rounded;
  // Reflect the rounded value through n. At a midpoint the reflection
  // is itself a float (use the next power of two for overflow).
  const other = 2 * n - (Number.isFinite(rounded) ? rounded : Math.sign(n) * 2 ** 128);
  if (Math.fround(other) !== other) return rounded;
  // Even the midpoint between zero and the smallest subnormal is an
  // integer in units of 2^-150. Compare at 150 decimal places, keeping
  // any further nonzero digits. Exact ties keep ties-to-even.
  const middle = BigInt(n * 2 ** 150) * 5n ** 150n;
  const p = position(text, 150);
  if (!p || (p.floor === middle && !p.fraction)) return rounded;
  return (p.floor < middle) === (other < n) ? other : rounded;
}

/** @typedef {NonNullable<ReturnType<typeof decimalGrid>>} Grid */

/** @param {bigint} n @param {number} places */
function point(n, places) {
  if (!places) return String(n);
  const digits = String(n < 0n ? -n : n).padStart(places + 1, "0");
  return (n < 0n ? "-" : "") + digits.slice(0, -places) + "." + digits.slice(-places);
}

/** One or ten steps, counting a snap in the requested direction as the first.
 * A blank steps from zero. Home and End select the endpoints directly.
 * @param {Grid} grid @param {number} by */
function target({ lo, last, stride, places, read, draft, value, float }, by) {
  const { floor, fraction } = draft;
  const up = by > 0;
  const current = read(value);
  /** @param {bigint} n */
  const same = n => float ? read(n + "e-" + places) === current : n === floor && !fraction;
  let result = up ? last : lo;
  if (Number.isFinite(by)) {
    const offset = ((floor - lo) % stride + stride) % stride;
    let next = floor - offset + (up ? stride : offset || fraction ? 0n : -stride);
    // Distinct decimals can represent one typed float. Cross the entire
    // run of aliases, not just one index, before counting the other nine.
    if (float && value && next >= lo && next <= last && same(next)) {
      const direction = up ? stride : -stride;
      let a = 0n, b = (result - next) / direction;
      while (a < b) {
        const mid = (a + b) / 2n;
        if (same(next + mid * direction)) a = mid + 1n;
        else b = mid;
      }
      next += b * direction;
    }
    result = next + BigInt(by - Math.sign(by)) * stride;
    result = result < lo ? lo : result > last ? last : result;
    if (value && (up ? result < floor || (result === floor && fraction) : result > floor)) return;
  }
  if (value && same(result)) return;
  return point(result, places);
}

/** @param {HTMLInputElement} input @param {number} by @param {Hints} [attrs] */
function step(input, by, attrs) {
  const grid = decimalGrid(input, attrs);
  if (!grid) return false;
  const value = target(grid, by);
  if (value === undefined) {
    // An alternate spelling of a selected endpoint can itself be blocked.
    const endpoint = point(by > 0 ? grid.last : grid.lo, grid.places);
    if (grid.float && input.value && grid.read(input.value) === grid.read(endpoint)) select(input, input.value);
    return false;
  }
  if (!grid.bound) {
    const probe = /** @type {HTMLInputElement} */ (input.cloneNode());
    probe.value = value;
    if (!probe.value || !probe.validity.valid) return false;
  }
  select(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}

/** Check each selection against the native hints, never a previous relaxation.
 * Reasserting an endpoint after reset() makes a fresh selection without editing
 * the draft. A pending reset can then undo only the old selection.
 * @param {HTMLInputElement} input @param {string} value */
function select(input, value) {
  restore(input);
  if (input.value !== value) input.value = value;
  const { stepMismatch, rangeOverflow, rangeUnderflow } = input.validity;
  if (!stepMismatch && !rangeOverflow && !rangeUnderflow) return;
  const before = hints(input);
  if (rangeOverflow) input.max = value;
  if (rangeUnderflow) input.min = value;
  if (input.validity.stepMismatch) input.step = "any";
  selected.set(input, { value, before, after: hints(input) });
}

const decimal = /^(-?)(\d*)(?:\.(\d+))?(?:e([+-]?\d+))?$/i;

/** The decimal places a number spells out (negative for a large exponent). @param {string} text */
function scale(text) {
  const m = decimal.exec(text);
  return (m?.[3]?.length ?? 0) - Number(m?.[4] ?? 0);
}

/** The integer floor and whether a decimal lies strictly above it, in grid-scale units.
 * @param {string} text @param {number} [places] */
function position(text, places = 0) {
  const m = decimal.exec(text);
  if (!m || !(m[2] || m[3])) return;
  const fraction = m[3] ?? "";
  const digits = (m[2] + fraction).replace(/^0+/, "");
  if (!digits) return { floor: 0n, fraction: false };
  const end = digits.length - fraction.length + Number(m[4] ?? 0) + places;
  if (end > 309 + places) return; // a finite native number has at most 309 integer digits
  if (end < 1) return { floor: m[1] ? -1n : 0n, fraction: true };
  const rest = /[1-9]/.test(digits.slice(end));
  const truncated = BigInt(m[1] + digits.slice(0, end).padEnd(end, "0"));
  return { floor: rest && m[1] ? truncated - 1n : truncated, fraction: rest };
}
