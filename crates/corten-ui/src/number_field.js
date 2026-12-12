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
  const fine = input.step === "any";
  if (fine && (!input.dataset.gridStep || event.defaultPrevented || input.disabled || input.readOnly)) return;
  const {key} = event;
  let by;
  if (key === "PageUp") by = 10;
  else if (key === "PageDown") by = -10;
  else if (!wide && key === "ArrowUp") by = 1;
  else if (!wide && key === "ArrowDown") by = -1;
  else if (key === "Home" && input.min) by = -Infinity;
  else if (key === "End" && input.max) by = Infinity;
  else return;
  const arrow = Math.abs(by) === 1;
  if (arrow && event.defaultPrevented) return;
  // Native arrows on step=any ignore the logical grid, even at its limit.
  const moved = step(input, by, wide, arrow);
  if (arrow ? fine || moved : !fine || moved !== undefined) event.preventDefault();
}

/** @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase */
export function sync(decrease, inputs, increase) {
  const [input, wide] = field(inputs);
  if (!input) return;
  if (wide) {
    const p = position(input.value), lo = position(input.min), hi = position(input.max);
    if (p && lo && hi) {
      decrease.disabled = input.disabled || p.floor < lo.floor || (p.floor === lo.floor && !p.fraction);
      increase.disabled = input.disabled || p.floor >= hi.floor;
      return;
    }
  }
  const fine = input.step === "any" && decimalGrid(input, true);
  const off = input.disabled || (input.step === "any" && !fine);
  const value = fine && input.value ? Number(input.value) : input.valueAsNumber;
  decrease.disabled = off || (!!input.min && value <= Number(fine ? point(fine.lo, fine) : input.min));
  increase.disabled = off || (!!input.max && value >= Number(fine ? point(fine.last, fine) : input.max));
}

/** One or ten steps; signed infinity selects an endpoint. False at a limit,
 * undefined without a selectable target (so Home and End can move the caret).
 * @param {HTMLInputElement} input @param {number} by @param {boolean} wide @param {boolean} [arrow] */
function step(input, by, wide, arrow = false) {
  if (input.disabled || input.readOnly) return false;
  const before = input.value, v = Number(before);
  const fine = input.step === "any";
  const grid = (wide || fine || by === Infinity) && decimalGrid(input, fine);
  if (grid) {
    if (fine && input.validity.badInput) return;
    const { lo, last, stride, places } = grid;
    let target;
    if (!Number.isFinite(by)) target = by > 0 ? last : lo;
    else if (fine) {
      // Bounds reads a float, not an index. Find the first strictly different
      // reading in the requested direction, even if trillions of indices alias.
      let l = 0n, r = (last - lo) / stride + 1n;
      while (l < r) {
        const m = (l + r) / 2n, n = Number(point(lo + m * stride, grid));
        if (by > 0 ? n <= v : n < v) l = m + 1n;
        else r = m;
      }
      target = lo + (l + BigInt(by > 0 ? by - 1 : by)) * stride;
    } else {
      const p = position(before || "0", places);
      if (!p) return false;
      const rem = ((p.floor - lo) % stride + stride) % stride;
      target = p.floor - rem + BigInt(by) * stride + (by < 0 && (rem || p.fraction) ? stride : 0n);
    }
    target = target < lo ? lo : target > last ? last : target;
    if (fine) {
      const n = Number(point(target, grid));
      const delta = n - v;
      if (before && (!delta || (Number.isFinite(by) && by * delta < 0))) return false;
      return select(input, before, String(n));
    }
    const p = position(before, places);
    if (p && ((!p.fraction && target === p.floor) || (Number.isFinite(by) && (by > 0 ? target <= p.floor : target > p.floor)))) return false;
    return select(input, before, point(target, grid));
  }
  if (fine || by === Infinity) return;
  if (by === -Infinity) input.value = input.min;
  else {
    // A long run of leading fractional zeros can put a legal draft outside
    // the native range. Only retry a misread spelling, never a rounded Number
    // or a coefficient too long for the engine to step from.
    const outside = input.validity.rangeUnderflow || input.validity.rangeOverflow;
    const lost = !wide && outside && input.step.includes(".") && /^(-?)0?\.0{18,}([1-9]\d{0,14})e[+-]?\d{1,3}$/i.exec(before);
    const places = lost && scale(before);
    if (lost && typeof places === "number" && Math.abs(places) <= 18) {
      const probe = /** @type {HTMLInputElement} */ (input.cloneNode());
      // A physical arrow won't move farther out of range; stepDown/stepUp can
      // instead snap to the bound, even when the draft only *looks* outside.
      const outward = by > 0 ? input.validity.rangeOverflow : input.validity.rangeUnderflow;
      const native = arrow && outward ? v : nativeStep(probe, by);
      probe.value = `${lost[1]}${lost[2]}e${-places}`;
      const next = probe.value && probe.validity.valid && probe.valueAsNumber === v ? nativeStep(probe, by) : native;
      if (native !== next) {
        if (by * (next - v) <= 0) return arrow && native !== v;
        input.value = probe.value;
        return stepped(input, before);
      }
    }
    if (arrow) return false;
    try {
      nativeStep(input, by);
    } catch {
      return false;
    }
  }
  return stepped(input, before);
}

/** @param {HTMLInputElement} input @param {number} by */
function nativeStep(input, by) {
  if (by > 0) input.stepUp(by);
  else input.stepDown(-by);
  return Number(input.value);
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
  const { gridMin, gridMax, gridStep } = input.dataset;
  const [a, b, s] = fine ? [gridMin, gridMax, gridStep] : [input.min, input.max, input.step];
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
