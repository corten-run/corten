// @ts-check
// NumberField's keys and buttons share one decimal grid. Without this module
// the input has the same native bounds and step as a plain number input.

import { keep } from "corten";

/** The field's press and hold, and the button each pointer is pressing, by pointer id. */
const held = () => keep(() => ({ timer: 0, pressed: /** @type {Map<number, HTMLButtonElement>} */ (new Map()) }));

/** @param {Map<HTMLInputElement, boolean>} inputs */
const field = inputs => inputs.keys().next().value;

/**
 * When the field joins the page: the buttons match the value, after a form reset too (which
 * sends no `input`), and a hold ends wherever the pointer is released.
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 * @param {AbortSignal} signal
 */
export function connect(decrease, inputs, increase, signal) {
  const i = field(inputs);
  if (!i) return;
  original.set(i, hints(i));
  sync(decrease, inputs, increase);
  // `reset` comes before the form puts its values back.
  const form = i.form;
  if (form) {
    const add = form.addEventListener;
    (typeof add === "function" ? add : EventTarget.prototype.addEventListener).call(form, "reset", e => {
      // A step after reset() can select even the same value again before the timer runs.
      const prior = selected.get(i);
      setTimeout(() => {
        if (e.defaultPrevented) return;
        if (selected.get(i) === prior) restore(i);
        sync(decrease, inputs, increase);
      });
    }, { signal });
  }
  const s = held();
  /** @param {Event} e */
  const release = (e) => {
    clearTimeout(s.timer);
    if (!(e instanceof PointerEvent)) return s.pressed.clear(); // the window lost focus
    // Released on the button it pressed, a click follows, the press's own (`click` takes it);
    // released anywhere else, cancelled, or on a button now disabled (at a bound), none does.
    const id = e.pointerId, button = s.pressed.get(id);
    if (e.type !== "pointerup" || button?.disabled || !button?.contains(/** @type {Node} */ (e.target))) {
      s.pressed.delete(id);
    }
  };
  for (const type of ["pointerup", "pointercancel", "blur"]) addEventListener(type, release, { signal });
  signal.addEventListener("abort", () => clearTimeout(s.timer));
}

/**
 * Steps by `by` while the button is held.
 * @param {PointerEvent} e @param {HTMLButtonElement} button @param {Map<HTMLInputElement, boolean>} inputs @param {number} by
 */
export function press(e, button, inputs, by) {
  const i = field(inputs);
  if (!i || e.button !== 0 || button.disabled) return;
  // Keeps focus where it was (usually the input) and selects no text.
  e.preventDefault();
  const s = held();
  s.pressed.set(e.pointerId, button);
  // Wait 400 ms for a hold, then repeat every 60 ms.
  const tick = (delay = 60) => {
    if (grid(i)?.(by)) s.timer = setTimeout(tick, delay);
  };
  clearTimeout(s.timer);
  tick(400);
}

/**
 * Enter or Space on a button, or an assistive technology's click; the click that ends a pointer's
 * press has stepped already, on the press. A key's click has `detail` 0, so it always steps.
 * @param {MouseEvent} e @param {HTMLButtonElement} button @param {Map<HTMLInputElement, boolean>} inputs @param {number} by
 */
export function click(e, button, inputs, by) {
  const i = field(inputs);
  if (!i) return;
  if (e.detail > 0) {
    const { pressed } = held();
    for (const [id, down] of pressed) if (down === button) {
      pressed.delete(id);
      return;
    }
  }
  grid(i)?.(by);
}

const keys = new Map([
  ["ArrowUp", 1], ["ArrowDown", -1], ["PageUp", 10], ["PageDown", -10],
  ["Home", -Infinity], ["End", Infinity],
]);

/** @param {KeyboardEvent} e @param {Map<HTMLInputElement, boolean>} inputs */
export function key(e, inputs) {
  const i = field(inputs), by = keys.get(e.key);
  if (i && by && !e.defaultPrevented) grid(i, e)?.(by);
}

/** @typedef {{min: string, max: string, step: string}} Hints */
/** @type {WeakMap<HTMLInputElement, Hints>} */
const original = new WeakMap();
/** @type {WeakMap<HTMLInputElement, {value: string, before: Hints, after: Hints}>} */
const selected = new WeakMap();

const names = /** @type {const} */ (["min", "max", "step"]);
/** @param {HTMLInputElement} i */
const hints = ({ min, max, step }) => ({ min, max, step });
/** @param {Hints} a @param {Hints} b */
const matches = (a, b) => names.every(k => a[k] === b[k]);

/** Only undo overrides the widget made and the app hasn't since changed.
 * @param {HTMLInputElement} i */
function restore(i) {
  const saved = selected.get(i);
  if (!saved) return;
  selected.delete(i);
  const { before, after } = saved;
  for (const k of names) if (before[k] !== after[k] && i[k] === after[k]) i[k] = before[k];
}

/**
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 */
export function sync(decrease, inputs, increase) {
  const i = field(inputs);
  if (!i) return;
  const move = grid(i);
  decrease.disabled = !move?.(-1, false);
  increase.disabled = !move?.(1, false);
}

/** Keys, clicks and both button states ask the same question of the current grid.
 * @param {HTMLInputElement} i @param {KeyboardEvent} [e] */
function grid(i, e) {
  const saved = selected.get(i);
  if (saved && (saved.value !== i.value || !matches(i, saved.after))) restore(i);
  const attrs = selected.get(i)?.before ?? i;
  const { min, max, step } = attrs;
  if (i.matches(":disabled") || i.readOnly || step === "any") return;
  e?.preventDefault();
  if (i.validity.badInput) return;

  // Never reuse the server's endpoint on a grid the app has changed.
  const drawn = original.get(i);
  const bound = drawn && matches(attrs, drawn);
  const end = bound ? i.dataset.gridLast : null;
  // Only the origin and gap set the number of decimal places.
  const p = Math.max(0, scale(min), scale(step));
  if (p > 324) return;
  const lo = at(min, p), gap = at(step, p);
  const hi = at(end ?? max, p);
  const value = i.value, draft = at(value || "0", p);
  if (lo == null || hi == null || hi < lo || !gap || gap < 0n || draft == null) return;
  const last = hi - (hi - lo) % gap;
  const read = i.hasAttribute("data-grid-f32") ? f32 : Number;
  const current = end ? read(value) : draft;
  /** @param {bigint} n */
  const same = n => value && (end ? read(n / 2n + "e-" + p) : n) === current;

  /** @param {number} by */
  return (by, apply = true) => {
    const up = by > 0;
    const limit = up ? last : lo;
    let n = limit;
    if (Number.isFinite(by)) {
      // Count a directional snap as the first step, starting at zero for a blank.
      // The remainder must have the sign of the step, not of the draft.
      const dir = up ? gap : -gap;
      let next = draft + dir - ((draft - lo) % dir + dir) % dir;
      // Cross the whole run of aliases before counting the other nine steps.
      if (next >= lo && next <= last && same(next)) {
        let stop = limit;
        while (next !== stop) {
          const mid = next + (stop - next) / dir / 2n * dir;
          if (same(mid)) next = mid + dir;
          else stop = mid;
        }
      }
      n = next + BigInt(Math.abs(by) - 1) * dir;
      n = n < lo ? lo : n > last ? last : n;
    }
    if (same(n) || (value && Number.isFinite(by) && (up ? n < draft : n > draft))) {
      // A reset and a re-selection can leave identical text. Renew just this
      // selection's exception so a pending reset cannot revoke it.
      if (apply && end && same(limit)) select(i, value);
      return false;
    }
    if (!apply) return true;
    const text = point(n / 2n, p);
    if (!bound) {
      const probe = /** @type {HTMLInputElement} */ (i.cloneNode());
      probe.value = text;
      if (!probe.value || !probe.validity.valid) return false;
    }
    select(i, text);
    for (const type of ["input", "change"]) i.dispatchEvent(new Event(type, { bubbles: true }));
    return true;
  };
}

/** Relax only conflicting hints, never relying on an earlier selection.
 * @param {HTMLInputElement} i @param {string} value */
function select(i, value) {
  restore(i);
  if (i.value !== value) i.value = value;
  const v = i.validity;
  if (!v.stepMismatch && !v.rangeOverflow && !v.rangeUnderflow) return;
  const before = hints(i);
  if (v.rangeOverflow) i.max = value;
  if (v.rangeUnderflow) i.min = value;
  if (v.stepMismatch) i.step = "any";
  selected.set(i, { value, before, after: hints(i) });
}

/** A second rounding can disagree with the handler's direct f32 read only
 * at a binary32 midpoint. The reflection through it is the other float.
 * @param {string} text */
function f32(text) {
  const n = +text, r = Math.fround(n);
  if (n === r || Math.abs(n) >= 2 ** 128) return r;
  const other = 2 * n - (Number.isFinite(r) ? r : Math.sign(n) * 2 ** 128);
  if (Math.fround(other) !== other) return r;
  // Even the smallest midpoint is an integer in units of 2^-150.
  const mid = 2n * BigInt(n * 2 ** 150) * 5n ** 150n;
  const draft = at(text, 150);
  return draft != null && draft !== mid && (draft < mid) === (other < n) ? other : r;
}

/** @param {bigint} n @param {number} p */
function point(n, p) {
  if (!p) return String(n);
  const d = String(n < 0n ? -n : n).padStart(p + 1, "0");
  return (n < 0n ? "-" : "") + d.slice(0, -p) + "." + d.slice(-p);
}

const decimal = /^(-?)(\d*)(?:\.(\d+))?(?:e([+-]?\d+))?$/i;

/** @param {string} text */
function scale(text) {
  const m = decimal.exec(text);
  return (m?.[3]?.length ?? 0) - Number(m?.[4] ?? 0);
}

/** Grid units are even. A nonzero tail lies strictly between two units:
 * keep the odd position between them, however far out its first digit is.
 * @param {string} text @param {number} p */
function at(text, p) {
  const m = decimal.exec(text);
  if (!m || !(m[2] || m[3])) return;
  const fraction = m[3] ?? "";
  const d = (m[2] + fraction).replace(/^0+/, "");
  if (!d) return 0n;
  const end = d.length - fraction.length + Number(m[4] ?? 0) + p;
  if (end > 309 + p) return; // at most 309 integer digits in a finite native number
  const n = end < 1 ? 1n :
    2n * BigInt(d.slice(0, end).padEnd(end, "0")) + BigInt(/[1-9]/.test(d.slice(end)));
  return m[1] ? -n : n;
}
