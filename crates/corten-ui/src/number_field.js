// @ts-check
// Native stepping is the ordinary path. Wide integers and fine decimal grids use exact
// positions. A step sends input and change.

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
  const [input, wide] = field(inputs);
  if (!input || event.button !== 0 || button.disabled) return;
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
  const [input, wide] = field(inputs);
  if (!input) return;
  const { pressed } = held();
  const pointer = event.detail > 0 ? [...pressed].find(([, pressing]) => pressing === button)?.[0] : undefined;
  if (pointer === undefined) step(input, by, wide);
  else pressed.delete(pointer);
}

/** @param {KeyboardEvent} event @param {Map<HTMLInputElement, boolean>} inputs */
export function key(event, inputs) {
  const [input, wide] = field(inputs);
  if (!input) return;
  if (input.step === "any") {
    if (!input.dataset.gridStep || event.defaultPrevented || input.disabled || input.readOnly) return;
    const { key } = event;
    let by;
    if (key === "ArrowUp") by = 1;
    else if (key === "ArrowDown") by = -1;
    else if (key === "PageUp") by = 10;
    else if (key === "PageDown") by = -10;
    else if (key === "Home") by = -Infinity;
    else if (key === "End") by = Infinity;
    else return;
    // Native arrows ignore the logical grid, even at a limit. Without
    // a selectable target Home and End still move the caret.
    if (fineStep(input, by) !== undefined || Math.abs(by) === 1) event.preventDefault();
    return;
  }
  if (event.key === "PageUp" || event.key === "PageDown") step(input, event.key === "PageUp" ? 10 : -10, wide);
  else if (event.key === "Home" && input.min !== "") set(input, input.min, wide);
  else if (event.key === "End" && input.max !== "") set(input, input.max, wide, true);
  else return;
  event.preventDefault();
}

/**
 * Disables each button at its bound, and both when there is no step to add.
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 */
export function sync(decrease, inputs, increase) {
  const [input, wide] = field(inputs);
  if (!input) return;
  if (input.step === "any" && input.dataset.gridStep) {
    const grid = decimalGrid(input, true);
    const value = input.value ? Number(input.value) : NaN;
    decrease.disabled = input.disabled || !grid || value <= Number(point(grid.lo, grid));
    increase.disabled = input.disabled || !grid || value >= Number(point(grid.last, grid));
    return;
  }
  const value = input.valueAsNumber;
  const known = !Number.isNaN(value);
  const off = input.disabled || input.step === "any";
  if (wide) {
    const p = position(input.value), lo = whole(input.min), hi = whole(input.max);
    if (p && lo !== undefined && hi !== undefined) {
      decrease.disabled = off || p.floor < lo || (p.floor === lo && !p.fraction);
      increase.disabled = off || p.floor >= hi;
      return;
    }
  }
  decrease.disabled = off || (known && input.min !== "" && value <= Number(input.min));
  increase.disabled = off || (known && input.max !== "" && value >= Number(input.max));
}

/**
 * Adds `by` steps; false when the value did not change (at a bound, or disabled).
 * @param {HTMLInputElement} input @param {number} by @param {boolean} wide
 */
function step(input, by, wide) {
  if (input.disabled || input.readOnly) return false;
  if (input.step === "any" && input.dataset.gridStep) return fineStep(input, by);
  const before = input.value;
  if (wide) {
    // A blank starts at zero, then the stepped target is clipped to the range. Using
    // the native first step here could round even the minimum off the integer grid.
    const p = position(before || "0"), lo = whole(input.min), hi = whole(input.max), stride = whole(input.step);
    if (p && lo !== undefined && hi !== undefined && lo <= hi && stride !== undefined && stride > 0n) {
      const n = p.floor, current = before && !p.fraction ? n : undefined;
      if (before && (by < 0 ? n < lo : n > hi || (n === hi && p.fraction))) return false;
      // Like stepUp/stepDown, count the next grid point in this direction as the first step.
      const offset = (n - lo) % stride;
      const remainder = offset < 0n ? offset + stride : offset;
      const target = n - remainder + BigInt(by) * stride + (by < 0 && (remainder || p.fraction) ? stride : 0n);
      return selectWhole(input, before, current, target < lo ? lo : target > hi ? hi : target);
    }
  }
  try {
    if (by > 0) input.stepUp(by);
    else input.stepDown(-by);
  } catch {
    return false; // step="any" has no step
  }
  return stepped(input, before);
}

/**
 * @param {HTMLInputElement} input @param {string} value @param {boolean} wide
 * @param {boolean} [atEnd] The maximum can be between steps.
 */
function set(input, value, wide, atEnd = false) {
  if (input.disabled || input.readOnly) return;
  const before = input.value;
  if (wide) {
    const bound = whole(value);
    if (bound !== undefined) return selectWhole(input, before, whole(before), bound);
  }
  if (atEnd) return end(input, before);
  input.value = value;
  return stepped(input, before);
}

/** @param {HTMLInputElement} input @param {string} before */
function end(input, before) {
  const grid = decimalGrid(input, false);
  if (!grid) return;
  const current = position(before, grid.places);
  if (current && !current.fraction && current.floor === grid.last) return;
  return select(input, before, point(grid.last, grid));
}

/** One or ten steps; signed infinity selects an endpoint. False at a limit,
 * undefined without a selectable target.
 * @param {HTMLInputElement} input @param {number} by */
function fineStep(input, by) {
  const grid = decimalGrid(input, true);
  if (!grid || input.validity.badInput) return;
  const before = input.value, v = Number(before);
  const { lo, last, stride } = grid;
  let target;
  if (!Number.isFinite(by)) target = by > 0 ? last : lo;
  else {
    // Bounds reads a float, not an index. Find the first strictly different
    // reading in the requested direction, even if trillions of indices alias.
    let l = 0n, r = (last - lo) / stride + 1n;
    while (l < r) {
      const m = (l + r) / 2n, n = Number(point(lo + m * stride, grid));
      if (by > 0 ? n <= v : n < v) l = m + 1n;
      else r = m;
    }
    target = lo + (l + BigInt(by > 0 ? by - 1 : by)) * stride;
    target = target < lo ? lo : target > last ? last : target;
  }
  const n = Number(point(target, grid));
  const delta = n - v;
  if (before && (!delta || (Number.isFinite(by) && by * delta < 0))) return false;
  // Prefer the exact decimal when it fits fixed input. A shorter decimal
  // can have the same binary64 reading but no longer be a multiple of the step.
  const value = grid.places <= 18 ? point(target, { places: grid.places, fine: false }) : String(n);
  return select(input, before, value);
}

/** @param {bigint} target @param {{places: number, fine: boolean}} grid */
function point(target, {places, fine}) {
  if (fine) return `${target}e-${places}`;
  if (!places) return String(target);
  const digits = String(target < 0n ? -target : target).padStart(places + 1, "0");
  return (target < 0n ? "-" : "") + digits.slice(0, -places) + "." + digits.slice(-places);
}

/** @param {HTMLInputElement} input @param {boolean} fine */
function decimalGrid(input, fine) {
  const [a, b, s] = fine ? [input.dataset.gridMin, input.dataset.gridMax, input.dataset.gridStep] : [input.min, input.max, input.step];
  if (!a || !b || !s) return;
  const places = Math.max(0, scale(a), scale(s));
  if (places > 324) return;
  const lo = position(a, places)?.floor, hi = position(b, places)?.floor, stride = position(s, places)?.floor;
  if (lo === undefined || hi === undefined || !stride || stride < 0n || hi < lo) return;
  let last = hi - (hi - lo) % stride;
  if (fine) {
    // Bounds reconstructs points and the nearest index in signed i128. Reserve
    // 17 decimal digits for aligning the shortest f64 reading at a finer scale:
    // origin, stride, distance and sum up to 10^20 still fit. Never rely on the
    // checker's approximate-index recovery beyond its exact arithmetic.
    const limit = 10n ** 20n;
    if (lo < -limit || lo > limit || stride > limit) return;
    if (Number(`${last + stride}e-${places}`) === Number(b)) last += stride;
    const ceiling = lo < 0n ? lo + limit : limit;
    if (last > ceiling) last = ceiling - (ceiling - lo) % stride;
  }
  return { lo, last, stride, places, fine };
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

/** @param {string} text */
function whole(text) {
  const p = position(text);
  return p && !p.fraction ? p.floor : undefined;
}

/** @param {HTMLInputElement} input @param {string} before @param {bigint | undefined} current @param {bigint} target */
function selectWhole(input, before, current, target) {
  if (current === target) return false;
  return select(input, before, String(target));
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
