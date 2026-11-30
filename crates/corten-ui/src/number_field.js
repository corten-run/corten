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
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 * @param {HTMLElement} root @param {AbortSignal} signal
 */
export function connect(decrease, inputs, increase, root, signal) {
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input] = pair;
  sync(decrease, inputs, increase, root);
  // `reset` comes before the form puts its values back.
  const form = input.form;
  if (form) {
    const add = form.addEventListener;
    (typeof add === "function" ? add : EventTarget.prototype.addEventListener).call(form, "reset", () => setTimeout(() => sync(decrease, inputs, increase, root)), { signal });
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

/** @param {KeyboardEvent} event @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLElement} root */
export function key(event, inputs, root) {
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input, wide] = pair;
  // With no step there is none to add ten of (`stepUp` throws), and Home and End move the caret,
  // as in a text field, rather than go to an endpoint. The arrow keys stay the browser's:
  // they can land on a hinted end, even if the handler refuses it.
  if (input.step === "any") return;
  if (event.key === "PageUp" || event.key === "PageDown") step(input, event.key === "PageUp" ? 10 : -10, wide);
  else if (event.key === "Home" && input.min !== "") step(input, "min", wide);
  else if (event.key === "End" && input.max !== "") step(input, "max", wide, root.dataset.stepEnd);
  else return;
  event.preventDefault();
}

/**
 * Disables each button at its bound, and both when there is no step to add.
 * @param {HTMLButtonElement} decrease @param {Map<HTMLInputElement, boolean>} inputs @param {HTMLButtonElement} increase
 * @param {HTMLElement} root
 */
export function sync(decrease, inputs, increase, root) {
  const pair = inputs.entries().next().value;
  if (!pair) return;
  const [input, wide] = pair;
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
  const drawn = !wide && !increase.disabled && known && root.dataset.stepEnd;
  if (drawn) {
    const last = endpoint(input, drawn)?.last;
    if (last && sameEnd(input.value, last)) increase.disabled = true;
  }
}

/** @param {HTMLInputElement} input @param {string} hint */
function endpoint(input, hint) {
  const [min, max, spacing, last, alias] = hint.split(",");
  return min === input.min && spacing === input.step && last && (input.max === max || input.max === last) ? { last, alias } : undefined;
}

/**
 * Adds steps or selects an end; false when there is no accepted edit.
 * @param {HTMLInputElement} input @param {number | "min" | "max"} by @param {boolean} wide @param {string} [drawn]
 */
function step(input, by, wide, drawn) {
  if (input.disabled || input.readOnly) return false;
  const before = input.value;
  if (wide) {
    if (typeof by === "string") {
      const bound = whole(input[by]);
      if (bound !== undefined) return selectWhole(input, before, whole(before), bound);
    } else {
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
  }
  return stepNative(input, by, wide ? undefined : drawn);
}

/**
 * Adds native steps or selects an end; false when there is no accepted edit.
 * @param {HTMLInputElement} field @param {number | "min" | "max"} by @param {string} [drawn]
 */
function stepNative(field, by, drawn) {
  const before = field.value;
  // A browser cannot restore the text of an unfinished edit such as "-".
  const input = !before && field.validity.badInput ? /** @type {HTMLInputElement} */ (field.cloneNode()) : field;
  const end = by === "max";
  const hint = drawn && endpoint(input, drawn);
  if (drawn && !hint) return false;
  const beforeValid = hint && fits(input);
  try {
    if (hint) {
      const { last, alias } = hint;
      input.value = alias ? input.max : last;
      if (alias && !fits(input)) input.value = last;
    } else if (typeof by === "string") input.value = input[by];
    else if (by > 0) input.stepUp(by);
    else input.stepDown(-by);

    const native = fits(input);
    const legacy = !hint && (!native || end || places(input.min || input.defaultValue) <= places(input.step)) && legacySpelling(input);
    if ((!native && !legacy) || (beforeValid && sameEnd(before, input.value, true))) {
      if (input === field && input.value !== before) field.value = before;
      return false;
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
  return changed(field, before);
}

/** The integer floor and whether a decimal lies strictly above it. This is all the
 * ordering a whole-number grid needs, including for a fraction typed between steps.
 * @param {string} text */
function position(text) {
  const m = /^(-?)(\d*)(?:\.(\d+))?(?:e([+-]?\d+))?$/i.exec(text);
  if (!m || !(m[2] || m[3])) return;
  const fraction = m[3] ?? "";
  const digits = (m[2] + fraction).replace(/^0+/, "");
  if (!digits) return { floor: 0n, fraction: false };
  const end = digits.length - fraction.length + Number(m[4] ?? 0);
  if (end > 309) return; // a finite native number has at most 309 integer digits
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
  // A number input can report an empty value while displaying an unfinished edit.
  // Test the target before writing: restoring that empty string loses the user's edit.
  const probe = /** @type {HTMLInputElement} */ (input.cloneNode());
  probe.value = String(target);
  const v = probe.validity;
  if (v.stepMismatch || v.rangeOverflow || v.rangeUnderflow) return false;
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

/** Compare alternative spellings only at a server-supplied ordinary endpoint.
 * Within the fixed grid's range, two different decimals of at most 15 significant
 * digits cannot round to the same double. For a longer spelling, don't infer equality.
 * The bound disables Increase for either zero; editing must preserve the sign the handler reads.
 * @param {string} before @param {string} end @param {boolean} signed */
function sameEnd(before, end, signed = false) {
  if (before === end) return true;
  const number = Number(end);
  const current = Number(before);
  if (signed ? !Object.is(current, number) : current !== number) return false;
  const digits = (/** @type {string} */ text) => (text.split(/[eE]/, 1)[0] ?? "").replace(/[-.]/g, "").replace(/^0+|0+$/g, "");
  const written = digits(before);
  return number === 0 ? written === "" : written.length <= 15 && digits(end).length <= 15;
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
