// @ts-check
// Native stepping is the ordinary path. Wide integers and fine decimal grids use exact
// positions. A step sends input and change.

import { keep } from "corten";

/** Milliseconds a button is held before it repeats, and between repeats. */
const HOLD = 400;
const REPEAT = 60;

/** The field's press and hold, and the button each pointer is pressing, by pointer id. */
const held = () => keep(() => ({ timer: 0, pressed: /** @type {Map<number, HTMLButtonElement>} */ (new Map()) }));

/**
 * When the field joins the page: the buttons match the value, after a form reset too (which
 * sends no `input`), and a hold ends wherever the pointer is released.
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 * @param {AbortSignal} signal
 */
export function connect(decrease, inputs, increase, signal) {
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input] = pair;
  sync(decrease, inputs, increase);
  // `reset` comes before the form puts its values back.
  const form = input.form;
  if (form) {
    const add = form.addEventListener;
    (typeof add === "function" ? add : EventTarget.prototype.addEventListener).call(form, "reset", () => setTimeout(() => sync(decrease, inputs, increase)), { signal });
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
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input, wide] = pair;
  if (event.button !== 0 || button.disabled) return;
  // Keeps focus where it was (usually the input) and selects no text.
  event.preventDefault();
  const s = held();
  s.pressed.set(event.pointerId, button);
  /** @param {number} delay */
  const tick = (delay) => {
    if (step(input, by, wide)) s.timer = setTimeout(() => tick(REPEAT), delay);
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
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input, wide] = pair;
  const { pressed } = held();
  const pointer = event.detail > 0 ? [...pressed].find(([, pressing]) => pressing === button)?.[0] : undefined;
  if (pointer === undefined) step(input, by, wide);
  else pressed.delete(pointer);
}

/** @param {KeyboardEvent} event @param {Map<HTMLInputElement, boolean>} inputs */
export function key(event, inputs) {
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input, wide] = pair;
  // A truly unstepped field leaves the caret and arrow keys to the browser.
  const fine = fineStep(input);
  if (input.step === "any" && !fine) return;
  if (event.key === "PageUp" || event.key === "PageDown") step(input, event.key === "PageUp" ? 10 : -10, wide);
  else if (fine && (event.key === "ArrowUp" || event.key === "ArrowDown")) step(input, event.key === "ArrowUp" ? 1 : -1, wide);
  else if (event.key === "Home" && input.min !== "") set(input, false, wide);
  else if (event.key === "End" && input.max !== "") set(input, true, wide);
  else return;
  event.preventDefault();
}

/**
 * Disables each button at its bound, and both when there is no step to add.
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 */
export function sync(decrease, inputs, increase) {
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input, wide] = pair;
  const fine = fineStep(input);
  const off = input.disabled || (input.step === "any" && !fine);
  const grid = exactGrid(input, wide, fine);
  const p = grid && gridPosition(input.value, grid);
  if (grid && p) {
    decrease.disabled = off || p.floor < grid.lo || (p.floor === grid.lo && !p.fraction);
    increase.disabled = off || p.floor >= grid.last;
    return;
  }
  const value = input.valueAsNumber;
  const known = !Number.isNaN(value);
  decrease.disabled = off || (known && input.min !== "" && value <= Number(input.min));
  increase.disabled = off || (known && input.max !== "" && value >= Number(input.max));
}

/**
 * Adds `by` steps; false when the value did not change (at a bound, or disabled).
 * @param {HTMLInputElement} input @param {number} by @param {boolean} wide
 */
function step(input, by, wide) {
  if (input.disabled || input.readOnly) return false;
  const before = input.value;
  const fine = fineStep(input);
  const grid = exactGrid(input, wide, fine);
  if (grid) {
    if (fine && input.validity.badInput) return false;
    // A blank starts at zero. The native first step could round even the minimum off-grid.
    const p = gridPosition(before || "0", grid);
    if (!p) return false;
    const target = advance(p, grid.lo, grid.last, grid.stride, by);
    if (before && (by > 0 ? target <= p.floor : target > p.floor)) return false;
    return selectPoint(input, before, p, target, grid);
  }
  if (fine) return false;
  try {
    if (by > 0) input.stepUp(by);
    else input.stepDown(-by);
  } catch {
    return false; // step="any" has no step
  }
  return stepped(input, before);
}

/** Like stepUp/stepDown, count the next grid point in this direction as the first step.
 * @param {{floor: bigint, fraction: boolean}} p @param {bigint} lo @param {bigint} hi
 * @param {bigint} stride @param {number} by */
function advance(p, lo, hi, stride, by) {
  const offset = (p.floor - lo) % stride;
  const remainder = offset < 0n ? offset + stride : offset;
  const target = p.floor - remainder + BigInt(by) * stride + (by < 0 && (remainder || p.fraction) ? stride : 0n);
  return target < lo ? lo : target > hi ? hi : target;
}

/**
 * @param {HTMLInputElement} input @param {boolean} atEnd @param {boolean} wide
 */
function set(input, atEnd, wide) {
  if (input.disabled || input.readOnly) return;
  const before = input.value;
  const fine = fineStep(input);
  if (fine && input.validity.badInput) return;
  const grid = exactGrid(input, wide, fine) ?? (atEnd && !fine ? decimalGrid(input.min, input.max, input.step) : undefined);
  if (grid) {
    return selectPoint(input, before, gridPosition(before, grid), atEnd ? grid.last : grid.lo, grid);
  }
  if (atEnd || fine) return;
  input.value = input.min;
  return stepped(input, before);
}

/** @param {HTMLInputElement} input */
function fineStep(input) {
  if (input.step === "any") return input.dataset.gridStep;
}

/** @param {HTMLInputElement} input @param {boolean} wide @param {string} [fine] */
function exactGrid(input, wide, fine) {
  if (fine) return decimalGrid(input.dataset.gridMin ?? input.min, input.dataset.gridMax ?? input.max, fine, true);
  if (!wide) return;
  const lo = whole(input.min), last = whole(input.max), stride = whole(input.step);
  if (lo === undefined || last === undefined || stride === undefined || last < lo || stride <= 0n) {
    return;
  }
  return { lo, stride, last, places: 0, rounded: false };
}

/** @typedef {{lo: bigint, stride: bigint, last: bigint, places: number, rounded: boolean}} Grid */

/** @param {string} minText @param {string} max @param {string} stepText @param {boolean} [rounded] @returns {Grid | undefined} */
function decimalGrid(minText, max, stepText, rounded = false) {
  // Native stepMismatch can accept a cap just above a step. Use the grid's decimal scale,
  // rounding the cap down to that scale before choosing the last step.
  const min = decimal.exec(minText), step = decimal.exec(stepText);
  if (!min || !step) return;
  const places = Math.max(0, (min[3]?.length ?? 0) - Number(min[4] ?? 0), (step[3]?.length ?? 0) - Number(step[4] ?? 0));
  if (places > 324) return; // smallest finite f64 has 324 decimal places
  const lo = position(minText, places), stride = position(stepText, places), hi = position(max, places);
  if (!lo || lo.fraction || !stride || stride.fraction || stride.floor <= 0n || !hi || hi.floor < lo.floor) return;
  let last = hi.floor - (hi.floor - lo.floor) % stride.floor;
  // The cap's shortest spelling can lie just below the actual last point.
  if (rounded && readPoint(last + stride.floor, places) === Number(max)) last += stride.floor;
  return { lo: lo.floor, stride: stride.floor, last, places, rounded };
}

/** @param {bigint} target @param {number} places */
function readPoint(target, places) {
  return Number(`${target}e-${places}`);
}

/** @param {string} text @param {Grid} grid */
function gridPosition(text, { lo, stride, places, rounded }) {
  const p = position(text, places);
  if (!p || !rounded) return p;
  const below = p.floor < lo ? lo : p.floor - (p.floor - lo) % stride;
  const value = Number(text);
  // The emitted shortest f64 spelling may lie on either side of its exact grid point.
  // Only equality after reading identifies the point; a real between-step edit still snaps.
  for (const point of [below, below + stride]) {
    if (readPoint(point, places) === value) return { floor: point, fraction: false };
  }
  return p;
}

/** @param {HTMLInputElement} input @param {string} before @param {ReturnType<typeof position>} p
 * @param {bigint} target @param {Grid} grid */
function selectPoint(input, before, p, target, { places, rounded }) {
  if (before && p && !p.fraction && p.floor === target) return false;
  if (rounded) {
    const value = readPoint(target, places);
    return before && Number(before) === value ? false : select(input, before, String(value));
  }
  const digits = String(target < 0n ? -target : target).padStart(places + 1, "0");
  const value = places ? digits.slice(0, -places) + "." + digits.slice(-places) : digits;
  return select(input, before, target < 0n ? "-" + value : value);
}

/**
 * Pads to the step's precision without rounding away digits (the minimum can start a
 * fractional grid on a whole step). When the value changed, tells the page as typing would.
 * @param {HTMLInputElement} input @param {string} before
 */
function stepped(input, before) {
  const step = input.step, value = input.value;
  const point = step.indexOf(".");
  if (value && point !== -1 && !/e/i.test(value) && !/e/i.test(step)) {
    const dot = value.indexOf(".");
    const whole = dot === -1 ? value.length : dot;
    const width = whole + step.length - point;
    if (value.length < width) input.value = (dot === -1 ? value + "." : value).padEnd(width, "0");
  }
  return changed(input, before);
}

const decimal = /^(-?)(\d*)(?:\.(\d+))?(?:e([+-]?\d+))?$/i;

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

/** @param {string} text */
function whole(text) {
  const p = position(text);
  return p && !p.fraction ? p.floor : undefined;
}

/** @param {HTMLInputElement} input @param {string} before @param {string} value */
function select(input, before, value) {
  // A number input can report an empty value while displaying an unfinished edit.
  // Test the target before writing: restoring that empty string loses the user's edit.
  const probe = /** @type {HTMLInputElement} */ (input.cloneNode());
  probe.value = value;
  const v = probe.validity;
  if (!probe.value || v.stepMismatch || v.rangeOverflow || v.rangeUnderflow) return false;
  input.value = probe.value;
  return changed(input, before);
}

/** @param {HTMLInputElement} input @param {string} before */
function changed(input, before) {
  if (input.value === before) return false;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}
