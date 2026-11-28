import { check } from "./helpers.mjs";

export async function numberField(page) {
  // NumberField
  const qty = page.locator("#qty");
  const qtyButtons = page.locator("[data-scope=ui-number-field]").first().locator("button");
  check("at the minimum, decrease is disabled", (await qtyButtons.nth(0).isDisabled()) && (await qty.inputValue()) === "1");
  await page.evaluate(() => {
    const w = /** @type {any} */ (window);
    w.changes = 0;
    document.querySelector("#qty")?.addEventListener("change", () => (w.changes += 1));
  });
  await qtyButtons.nth(1).click();
  check("increase steps once per click", (await qty.inputValue()) === "2", await qty.inputValue());
  check("a step sends change", (await page.evaluate(() => /** @type {any} */ (window).changes)) === 1);
  check("decrease is enabled above the minimum", !(await qtyButtons.nth(0).isDisabled()));
  await qty.focus();
  await page.keyboard.press("ArrowUp");
  check("the arrow keys step (native)", (await qty.inputValue()) === "3");
  await page.keyboard.press("PageUp");
  check("Page Up adds ten steps, up to the maximum", (await qty.inputValue()) === "10" && (await qtyButtons.nth(1).isDisabled()));
  await page.keyboard.press("Home");
  check("Home goes to the minimum", (await qty.inputValue()) === "1");
  await page.keyboard.press("End");
  check("End goes to the maximum", (await qty.inputValue()) === "10" && (await qtyButtons.nth(1).isDisabled()), await qty.inputValue());
  await page.keyboard.press("PageDown");
  check("Page Down takes ten steps off, down to the minimum", (await qty.inputValue()) === "1" && (await qtyButtons.nth(0).isDisabled()), await qty.inputValue());
  const box = await qtyButtons.nth(1).boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  // Held until it has repeated, however long a loaded machine takes to run the timers (#666): a
  // fixed wait counted the repeats the machine had time for.
  const repeated = await page.waitForFunction(() => Number(/** @type {HTMLInputElement} */ (document.getElementById("qty")).value) >= 4, null, { timeout: 10_000 }).then(() => true, () => false);
  await page.mouse.up();
  const held = Number(await qty.inputValue());
  check("press and hold repeats", repeated && held >= 4, String(held));
  await page.waitForTimeout(200);
  check("release stops the repeat", Number(await qty.inputValue()) === held);
  check("the button kept focus where it was", await page.evaluate(() => document.activeElement?.id === "qty"));
  await page.locator("[data-scope=ui-number-field]").nth(1).locator("button").nth(1).click();
  check("a step keeps the step's decimals", (await page.locator("#weight").inputValue()) === "0.6", await page.locator("#weight").inputValue());
  // Each field keeps its own state (keep()): while the quantity's button is held, the weight's
  // button still steps from the keyboard. Sharing one, the held pointer would make it skip.
  await qty.focus();
  await page.keyboard.press("Home");
  const before = Number(await qty.inputValue());
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  const holding = Number(await qty.inputValue());
  await page.locator("[data-scope=ui-number-field]").nth(1).locator("button").nth(1).press("Enter");
  const own = await page.locator("#weight").inputValue();
  await page.mouse.up();
  // The quantity stepped on the press, so its pointer was held while the weight stepped.
  check("each field keeps its own state", holding > before && own === "0.7", `quantity ${before} -> ${holding}, weight ${own}`);
  // A press released off its button makes no click, so nothing is left to skip the next key's. The
  // press and its release are sent in one task: from real input, a release more than 400 ms after
  // the press (a loaded machine) is a hold, which repeats, as it should (#666).
  await page.locator("[data-scope=ui-number-field]").nth(1).locator("button").nth(1).evaluate((button) => {
    const at = { bubbles: true, cancelable: true, composed: true, button: 0, pointerId: 9, isPrimary: true };
    button.dispatchEvent(new PointerEvent("pointerdown", at));
    document.body.dispatchEvent(new PointerEvent("pointerup", at));
  });
  await page.locator("[data-scope=ui-number-field]").nth(1).locator("button").nth(1).press("Enter");
  const after = await page.locator("#weight").inputValue();
  check("a press released elsewhere steps once, and the next key steps", after === "0.9", after);
  // A key's click right after a pointer's, in the same task (before any timer can run): the
  // pointer's stepped on its press, its click does not step again, and the key's does (#316).
  const sameTask = await page.locator("[data-scope=ui-number-field]").nth(1).locator("button").nth(1).evaluate((button) => {
    const input = /** @type {HTMLInputElement} */ (document.getElementById("weight"));
    const from = input.value;
    const at = { bubbles: true, cancelable: true, composed: true, button: 0, pointerId: 7, isPrimary: true };
    button.dispatchEvent(new PointerEvent("pointerdown", at));
    button.dispatchEvent(new PointerEvent("pointerup", at));
    button.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
    button.click();
    return `${from} -> ${input.value}`;
  });
  check("a key's click right after a pointer's steps once more", sameTask === "0.9 -> 1.1", sameTask);
  const fewer = page.locator("[data-scope=ui-number-field]").nth(1).locator("button").nth(0);
  for (const key of ["Enter", "Space", "Enter", "Space"]) await fewer.press(key);
  check("Enter and Space on decrease step down", (await page.locator("#weight").inputValue()) === "0.7", await page.locator("#weight").inputValue());
  const layout = await page.evaluate(() => {
    // The number field's root is a div; the wrapper that lays out its parts and the adornment holds it.
    const field = /** @type {Element} */ (document.querySelector("#weight")?.closest("[data-scope=ui-number-field]")?.parentElement);
    return Array.from(field.querySelectorAll("button, span, input"), (el) => [el.localName, Math.round(el.getBoundingClientRect().x)])
      .sort((a, b) => Number(a[1]) - Number(b[1]))
      .map((p) => p[0])
      .join(" ");
  });
  check("the design system orders an adornment between the parts", layout === "button span input button", layout);
  // A field with step="any" has no step for a button to add: both stay disabled
  // as the value changes, and Home leaves the value as typed rather than going to an end the field
  // may have to stay off (exclusive_min).
  const discount = page.locator("#discount");
  const discountButtons = page.locator("[data-scope=ui-number-field]").nth(2).locator("button");
  const discountHint = page.locator("#discount-hint");
  check("the discount has a visible, associated hint with the exclusive limits",
    (await discount.getAttribute("aria-describedby")) === "discount-hint" && await discountHint.isVisible() &&
    (await discountHint.textContent()) === "Enter a discount above 0 and below 100 percent, or none.");
  await discount.fill("37.5");
  await discount.press("Home");
  const stepless = [await discount.inputValue(), await discount.getAttribute("step"), await discountButtons.nth(0).isDisabled(), await discountButtons.nth(1).isDisabled()].join(" ");
  check("a number field with step any keeps both buttons disabled and Home leaves its value", stepless === "37.5 any true true", stepless);
  // The browser owns the arrow keys and may land on a hinted endpoint. It must not step past it.
  /** @param {string} from @param {string} key */
  const arrow = async (from, key) => {
    await discount.fill(from);
    await discount.press(key);
    return discount.evaluate((input) => ({ value: /** @type {HTMLInputElement} */ (input).value, valid: /** @type {HTMLInputElement} */ (input).validity.valid }));
  };
  const down = await arrow("0.5", "ArrowDown");
  check("step any: ArrowDown from 0.5 does not go below the minimum hint", down.valid && Number(down.value) >= 0 && Number(down.value) <= 0.5, JSON.stringify(down));
  const up = await arrow("99.5", "ArrowUp");
  check("step any: ArrowUp from 99.5 does not go above the maximum hint", up.valid && Number(up.value) >= 99.5 && Number(up.value) <= 100, JSON.stringify(up));
  // A number made in code is drawn with an exponent past 18 digits written out. Check that
  // the browser admits that prefill near either end.
  const drawnTiny = await discount.evaluate((input) => {
    const [min, max] = [input.getAttribute("min") ?? "", input.getAttribute("max") ?? ""];
    // The discount's own ends, and the mirror: below 0 (exclusive_max), from -1.
    return [["1e-20", min, max], ["-1e-20", "-1", "0"]].map(([value, min, max]) => {
      const i = document.createElement("input");
      Object.assign(i, { type: "number", step: "any", min, max });
      i.setAttribute("value", value);
      return i.validity.valid;
    }).join(" ");
  });
  check("step any: a tiny number drawn with an exponent is inside the drawn ends, above 0 and below it", drawnTiny === "true true", drawnTiny);
  // The Rust render tests pin these attributes. In particular the stepped writer must not mix
  // an exponent min and step with a fixed-notation prefilled value.
  const otherBounds = await page.evaluate(() => {
    const input = () => document.createElement("input");
    const [tiny, positive, negative] = [input(), input(), input()];
    const fixed = "0.00000000000000000001";
    Object.assign(tiny, { type: "number", min: fixed, step: fixed, max: "1" });
    tiny.setAttribute("value", fixed);
    Object.assign(positive, { type: "number", min: "-3.4028235e38", max: "3.4028235e38", step: "any", value: "1e39" });
    Object.assign(negative, { type: "number", min: "-3.4028235e38", max: "3.4028235e38", step: "any", value: "-1e39" });
    return [tiny.validity.valid, positive.validity.rangeOverflow, negative.validity.rangeUnderflow].join(" ");
  });
  check("the prefilled tiny stepped value is valid and finite f32 bounds block overflow in both directions",
    otherBounds === "true true true", otherBounds);
  await discount.fill("");
  await stepBase(page);
  return { qty, qtyButtons };
}

/** @param {import("@playwright/test").Page} page */
async function stepBase(page) {
  // The last check navigates by a real GET, without disturbing the shared gallery form.
  const probe = await page.context().newPage();
  try {
    await probe.goto(page.url());
    await probe.waitForFunction(() => document.querySelector('[data-scope=ui-combo-box] [role="combobox"]:not([hidden])'));
    await incompleteDraft(probe);
    await stepCases(probe);
  } finally {
    await probe.close();
  }
}

/** @param {import("@playwright/test").Page} page */
async function incompleteDraft(page) {
  const admits = await page.locator("#weight").evaluate(weight => {
    const form = document.createElement("form");
    form.id = "draft-smoke";
    const field = weight.closest("[data-scope=ui-number-field]").cloneNode(true);
    const i = field.querySelector("input");
    i.id = "draft-smoke-input";
    for (const button of field.querySelectorAll("button")) button.setAttribute("aria-controls", i.id);
    form.append(field);
    document.body.append(form);
    Object.assign(i, { min: "0", max: "0.000000001", step: "0.0000000000000000029", required: false, value: "" });
    form.oninput = () => {
      form.events.push("input");
      if (i.validity.customError) { form.events.push("app-error"); i.setCustomValidity(""); }
    };
    form.onchange = () => form.events.push("change");
    i.oninvalid = () => form.events.push("invalid");
    form.onsubmit = e => { e.preventDefault(); form.events.push("submit"); };
    form.events = [];
    const endpoint = i.cloneNode();
    endpoint.value = "0.0000000009999999994";
    return endpoint.validity.valid;
  });
  // Use the keyboard: assigning "-" would sanitize it to genuinely empty.
  const input = page.locator("#draft-smoke-input"), form = page.locator("#draft-smoke");
  for (const key of ["End", "Home", "PageUp", "Increase", "PageDown", "Decrease", "Empty"]) {
    if (key === "PageDown") await input.evaluate(i => Object.assign(i, { min: "-10", max: "10", step: "1" }));
    await input.fill("");
    if (key !== "Empty") {
      await input.press("-");
      check(`${key} starts with an unobservable number draft`, await input.evaluate(i => i.value === "" && i.validity.badInput));
    }
    await form.evaluate(f => { f.events.length = 0; });
    if (key === "Home") await input.evaluate(i => i.setCustomValidity("Edit this value"));
    if (key === "Increase" || key === "Decrease") await form.getByRole("button").nth(Number(key === "Increase")).click();
    else if (key !== "Empty") await input.press(key);
    const state = await form.evaluate(f => {
      const i = f.querySelector("input");
      f.requestSubmit();
      return { value: i.value, bad: i.validity.badInput, events: f.events.join(" ") };
    });
    const refuses = key === "End" && !admits;
    check(`${key} submits only an accepted number edit or a genuinely empty optional field`,
      state.bad === refuses && state.events === (refuses ? "invalid" : key === "Empty" ? "submit" :
        key === "Home" ? "input app-error change submit" : "input change submit") &&
      (refuses || key === "Empty" ? state.value === "" : key === "End" ? Number(state.value) === 9.999999994e-10 : state.value !== ""),
      JSON.stringify(state));
    if (refuses) {
      await input.press("1");
      check("typing can finish the original minus after a refused End", Number(await input.inputValue()) === -1);
    }
  }
  await form.evaluate(f => f.remove());
}

/** @param {import("@playwright/test").Page} page */
async function stepCases(page) {
  const tiny = { min: "0", max: "0.000000000000000001", step: "0.0000000000000000001" };
  const cases = [
    { name: "a fractional minimum with a whole step", min: "0.5", step: "1", from: "0.5", to: "1.5" },
    { name: "a fractional value step base without a minimum", min: null, step: "0.25", from: "0.125", to: "0.375" },
    { name: "a step that pads an exact value", min: "0.25", step: "0.25", from: "0.75", to: "1.00" },
    { name: "a scale set by the minimum", min: "0.50", step: "1", from: "0.50", to: "1.50" },
    { name: "the last whole step below the maximum", min: "0", max: "2.4", step: "1", from: "0", key: "End", to: "2" },
    { name: "an aligned maximum", min: "0", max: "2", step: "1", from: "0", key: "End", to: "2" },
    { name: "a maximum just above a whole step", min: "0", max: "2.00000001", step: "1", from: "0", key: "End", to: "2" },
    { name: "a maximum just below a whole step", min: "0", max: "1.99999999", step: "1", from: "0", key: "End", to: "1" },
    { name: "a large maximum between cent steps", min: "1000000000000", max: "1000000000000.025", step: "0.01", from: "1000000000000", key: "End", to: "1000000000000.02" },
    { name: "the last fractional step below the maximum", min: "0.25", max: "0.9", step: "0.5", from: "0.25", key: "End", to: "0.75" },
    { name: "the last step below a negative maximum", min: "-2.3", max: "-0.1", step: "1", from: "-2.3", key: "End", to: "-0.3" },
    { name: "an exponent value in its native notation", min: "-5e-7", step: "0.00000001", from: "0", key: "Home", to: "-5e-7" },
    { name: "a value at a precision beyond toFixed", min: "0.5", step: `0.${"0".repeat(100)}1`, from: "1", key: "Home", to: "0.5" },
    { name: "a tiny aligned maximum", ...tiny, from: "0", key: "End", to: "0.0000000000000000010" },
    { name: "the last step up to a tiny maximum", ...tiny, from: "9e-19", to: "0.0000000000000000010", terminal: true },
    { name: "an off-grid edit above the endpoint", min: "0", max: "2.4", step: "1", from: "2", edit: "2.2", to: "2", terminal: true },
    { name: "an edit distinct from the endpoint at double precision", min: "0", max: "2.4", step: "1", from: "2", edit: "2.00000000000000001", to: "2", terminal: true },
  ];
  for (const key of ["End", undefined, "PageUp"]) {
    cases.push({ name: `the edit that clears an app error on ${key || "Increase"}`,
      min: "0", max: "1", step: "0.5", from: "0.5", to: "1.0", key, custom: true, terminal: true });
  }
  const fine = { min: "10", max: "11", step: "0.000000000000009", from: "10" };
  // Chrome and WebKit admit this spelling of the native step result; Firefox
  // rejects it. An engine that admits neither spelling must keep the draft.
  const fineValue = await page.evaluate((fine) => {
    const input = document.createElement("input");
    Object.assign(input, { type: "number", min: fine.min, max: fine.max, step: fine.step, value: fine.from });
    input.stepUp(10);
    if (input.validity.valid) return input.value;
    const number = input.valueAsNumber;
    input.value = "10.000000000000099";
    return input.validity.valid && input.valueAsNumber === number ? input.value : fine.from;
  }, fine);
  cases.push({ name: "a submittable interior Page Up at fifteen decimal places", ...fine, key: "PageUp",
    to: fineValue, events: Number(fineValue !== fine.from) });
  // Ask an unenhanced number input which spellings this engine accepts. In Chromium
  // and WebKit a mathematically aligned endpoint here fails native form validation.
  const limits = { min: "0", max: "0.000000001", step: "0.0000000000000000029" };
  const last = "0.0000000009999999994";
  for (const [key, from] of [["End", "0"], [undefined, "0.0000000009999999965"],
    ["PageUp", "0.0000000009999999936"], [undefined, last]]) {
    const { admits, native } = await page.evaluate(({ limits, last, from, key }) => {
      const input = document.createElement("input");
      Object.assign(input, { type: "number", ...limits, value: last });
      const admits = input.validity.valid;
      input.value = from;
      if (key !== "End") input.stepUp(key === "PageUp" ? 10 : 1);
      return { admits, native: input.validity.valid ? input.value : from };
    }, { limits, last, from, key });
    const to = admits ? last : native;
    cases.push({ name: `the native-admitted result of ${key || "Increase"} from ${from}`, ...limits,
      from, key, to, alternate: admits && Number(native) === Number(last) ? native : to,
      events: to !== from ? 1 : 0, enabled: !(admits && from === last), terminal: admits });
  }
  // An independent oracle: enumerate the legal values in integer hundredths, then
  // put the maximum just below, on, and just above a grid point.
  for (const base of [-125, 25]) for (const stride of [5, 50, 100]) for (const offset of [-1, 0, 1]) {
    const limit = base + 4 * stride + offset;
    let last = base;
    while (last + stride <= limit) last += stride;
    const hundredths = (n) => (n / 100).toFixed(2);
    cases.push({ name: `the last step from ${base}/100 by ${stride}/100 through ${limit}/100`,
      min: hundredths(base), step: hundredths(stride), max: hundredths(limit), from: hundredths(last - stride),
      to: hundredths(last), terminal: true });
  }
  await page.evaluate(() => {
    const form = document.createElement("form");
    form.id = "step-base-smoke";
    form.action = "/health/live";
    document.body.append(form);
  });
  const rebound = await page.locator("#weight").evaluate((input) => {
    const increase = input.nextElementSibling;
    const end = () => {
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true, cancelable: true }));
      return [input.value, increase.disabled];
    };
    Object.assign(input, { min: "0", max: "2.4", step: "1", value: "0" });
    const states = [end()];
    input.max = "3.4";
    states.push(end());
    input.min = "0.25";
    states.push(end());
    input.step = "0.7";
    states.push(end());
    input.removeAttribute("min");
    input.defaultValue = "1e-1";
    states.push(end());
    // A DOM override outside the bounded decimal domain leaves the draft alone.
    input.step = "1e-999999999";
    states.push(end());
    return states;
  });
  check("End recomputes from changed max, min, step and value base, without expanding an unbounded exponent",
    JSON.stringify(rebound) === JSON.stringify([["2", true], ["3", true], ["3.25", true], ["3.05", true], ["2.9", true], ["2.9", false]]),
    JSON.stringify(rebound));
  const displayed = [];
  for (const [i, { name, min, max, step, from, to, key, terminal, edit, custom = false, events = 1, enabled = true, alternate = to }] of cases.entries()) {
    await page.locator("#weight").evaluate((weight, { i, min, max, step, from }) => {
      const form = document.getElementById("step-base-smoke");
      const field = /** @type {Element} */ (weight.closest("[data-scope=ui-number-field]")?.cloneNode(true));
      const input = /** @type {HTMLInputElement} */ (field.querySelector("input"));
      input.name = input.id = `case-${i}`;
      for (const button of field.querySelectorAll("button")) button.setAttribute("aria-controls", input.id);
      if (min === null) input.removeAttribute("min");
      else input.min = min;
      if (max !== undefined) input.max = max;
      input.step = step;
      input.setAttribute("value", from);
      input.value = from;
      form.append(field);
    }, { i, min, max, step, from });
    const control = page.locator(`#case-${i}`);
    if (edit) {
      check("Increase is disabled before editing the last legal value", await control.evaluate((input) => input.nextElementSibling.disabled));
      await control.fill(edit);
    }
    const state = await control.evaluate((input, { key, custom }) => {
      const increase = input.nextElementSibling;
      let changes = 0, inputs = 0;
      input.addEventListener("change", () => changes++);
      let appError = false, mismatch = false;
      if (custom) input.setCustomValidity("Edit this value before submitting");
      input.addEventListener("input", () => {
        inputs++;
        mismatch ||= input.validity.stepMismatch;
        if (custom) {
          appError = input.validity.customError;
          input.setCustomValidity("");
        }
      });
      const draft = input.value, enabled = !increase.disabled;
      if (key) input.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
      else increase.click();
      return { draft, enabled, value: input.value, valid: input.validity.valid, inputs, changes, appError, mismatch, atEnd: increase.disabled };
    }, { key, custom });
    displayed.push(state.value);
    check(`NumberField keeps ${name} valid`, state.valid && !state.mismatch && state.appError === custom && state.inputs === events && state.changes === events &&
      state.draft === (edit ?? from) && (key || state.enabled === enabled) && (state.value === to || state.value === alternate) &&
      (terminal !== undefined ? state.atEnd === terminal : key !== "End" || state.atEnd), JSON.stringify(state));
  }
  const overflow = await page.locator("#weight").evaluate((input) => {
    const form = document.createElement("form");
    form.id = "overflow-smoke";
    document.body.append(form);
    input.setAttribute("form", form.id);
    Object.assign(input, { min: "0.5", max: "2.5", step: "1", value: "3.5" });
    input.dispatchEvent(new Event("input", { bubbles: true }));
    let changes = 0, inputs = 0, rejected = 0, submitted = 0;
    input.addEventListener("input", () => inputs++);
    input.addEventListener("change", () => changes++);
    input.addEventListener("invalid", () => rejected++);
    form.addEventListener("submit", event => { event.preventDefault(); submitted++; });
    input.nextElementSibling.click();
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "PageUp", bubbles: true, cancelable: true }));
    form.requestSubmit();
    return { value: input.value, inputs, changes, rejected, submitted };
  });
  check("Increase and Page Up leave an aligned overflow for native submission to reject",
    overflow.value === "3.5" && !overflow.inputs && !overflow.changes && overflow.rejected === 1 && !overflow.submitted, JSON.stringify(overflow));
  const form = page.locator("#step-base-smoke");
  if (!await form.evaluate((f) => f.checkValidity())) {
    check("the browser admits every stepped value for submission", false);
    return;
  }
  const action = new URL("/health/live", page.url());
  const [response] = await Promise.all([
    page.waitForResponse((r) => r.request().isNavigationRequest() && r.url().split("?")[0] === action.href),
    form.evaluate((f) => f.requestSubmit()),
  ]);
  const sent = new URL(response.url()).searchParams;
  check("the native form submits the exact stepped values to the gallery", response.ok() &&
    sent.size === displayed.length && displayed.every((value, i) => sent.get(`case-${i}`) === value), sent.toString());
}
