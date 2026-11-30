import { base, check } from "./helpers.mjs";

async function endTwice(input, last) {
  const counts = await input.evaluateHandle(i => {
    const events = [];
    for (const type of ["input", "change"]) i.addEventListener(type, () => events.push(type));
    return events;
  });
  try {
    await input.press("End");
    await input.press("End");
    check("End reaches " + last + " and fires input/change only once",
      await input.inputValue() === last && (await counts.jsonValue()).join(",") === "input,change");
  } finally { await counts.dispose(); }
}

/** @param {import("playwright").Browser} browser */
export async function integerSteps(browser) {
  const last = "18014398509481993";
  for (const script of [true, false]) {
    const page = await browser.newPage({ javaScriptEnabled: script });
    try {
      await page.goto(base + "/integer-steps");
      const copies = page.getByLabel("Copies", { exact: true });
      const serial = page.getByLabel("Serial", { exact: true });
      for (const field of [copies, serial]) {
        const initial = await field.inputValue();
        await field.fill("");
        check("an empty required integer prevents submission", await field.evaluate(i => i.validity.valueMissing && !i.form.checkValidity()));
        await field.fill(initial);
      }
      check("integer inputs advertise reachable maxima", await copies.getAttribute("max") === "100000000" && await serial.getAttribute("max") === last);
      if (script) {
        await endTwice(copies, "100000000");
        check("Increase is disabled at the last whole step below the declared cap", await page.getByRole("button", { name: "More copies" }).isDisabled());
        const next = page.getByRole("button", { name: "Next serial" }), prev = page.getByRole("button", { name: "Previous serial" });
        await serial.fill("");
        await next.click();
        check("the first click from blank preserves the native integer", await serial.inputValue() === "18014398509481990");
        await serial.fill("18014398509481990.5");
        check("a fraction strictly between the endpoints enables both buttons", await next.isEnabled() && await prev.isEnabled());
        if (await next.isEnabled()) await next.click();
        check("Increase from that fraction reaches the next exact grid point", await serial.inputValue() === last);
        await serial.fill("0");
        await next.click();
        check("Increase below the wide minimum lands on the exact minimum", await serial.inputValue() === "18014398509481990");
        await next.click();
        check("Increase can reach the adjacent integer with the same valueAsNumber", await serial.inputValue() === last && await next.isDisabled() && await prev.isEnabled());
        await serial.fill("180143985094819930e-1");
        await prev.click();
        check("Decrease from an equivalent exponent spelling reaches the minimum", await serial.inputValue() === "18014398509481990" && await prev.isDisabled());
        await endTwice(serial, last);
      } else {
        await copies.fill("100000001");
        check("an unstepped cap is natively refused", await copies.evaluate(i => i.validity.rangeOverflow));
        await copies.fill("100000000");
        await serial.fill(last);
      }
      const [answer] = await Promise.all([
        page.waitForResponse(r => r.request().method() === "POST" && new URL(r.url()).pathname === "/integer-steps"),
        page.getByRole("button", { name: "Submit" }).click(),
      ]);
      check("the typed handler accepts the exact integer endpoints " + (script ? "with script" : "without script"),
        answer.status() === 200 && await answer.text() === "100000000 " + last);
      if (script) {
        // Separate from the actual form POST. The engines disagree on native validity
        // at this endpoint; the widget must not exchange a valid value for a refusal.
        await page.goto(base + "/integer-steps");
        const nativeEnd = await serial.evaluate(i => {
          const probe = document.createElement("input");
          Object.assign(probe, { type: "number", min: "0", max: "9007199254740993", step: "3", value: "9007199254740993" });
          i.min = probe.min;
          i.max = probe.max;
          i.value = "0";
          return probe.validity.valid ? probe.value : "0";
        });
        await serial.press("End");
        check("a wide End never strands the form on a native step mismatch", await serial.inputValue() === nativeEnd && await serial.evaluate(i => i.validity.valid));
        await serial.evaluate(i => { i.required = false; });
        await serial.fill("");
        await serial.pressSequentially("1e");
        const unfinished = await serial.evaluate(i => i.validity.badInput && !i.form.checkValidity());
        await serial.press("End");
        if (nativeEnd === "0") {
          check("a refused End preserves an unfinished optional entry", unfinished && await serial.evaluate(i => i.validity.badInput && !i.form.checkValidity()));
        }
        const fromAbove = await serial.evaluate(i => {
          Object.assign(i, { min: "10000000000000000", max: "10000000000000999", step: "3", value: "10000000000001001" });
          const probe = i.cloneNode();
          probe.value = "10000000000000972";
          return probe.validity.valid ? probe.value : i.value;
        });
        await serial.press("PageDown");
        check("Page Down from above the range counts ten grid points before clipping", await serial.inputValue() === fromAbove, await serial.inputValue());
        const wideStep = await serial.evaluate(i => {
          Object.assign(i, { min: "-9007199254740991", max: "2", step: "9007199254740993", value: "-9007199254740991" });
          const probe = i.cloneNode();
          probe.value = i.max;
          return probe.validity.valid ? i.max : i.value;
        });
        await serial.press("PageUp");
        check("a step wider than both endpoints does not select an off-grid integer", await serial.inputValue() === wideStep);
        for (const [min, max, action, first] of [
          ["9007199254740993", "9007199254740999", "Next serial", "9007199254740993"],
          ["-9007199254740999", "-9007199254740993", "Previous serial", "-9007199254740993"],
          ["-9007199254740993", "9007199254740993", "PageUp", "19"],
        ]) {
          const expected = await serial.evaluate((i, [min, max, first]) => {
            Object.assign(i, { min, max, step: "2", value: "" });
            i.dispatchEvent(new Event("input", { bubbles: true }));
            const probe = i.cloneNode();
            probe.value = first;
            return probe.validity.valid ? first : "";
          }, [min, max, first]);
          if (action === "PageUp") await serial.press(action);
          else await page.getByRole("button", { name: action }).click();
          check(action + " from blank on the grid starting at " + min, await serial.inputValue() === expected, await serial.inputValue());
        }
      }
    } finally { await page.close(); }
  }
}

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
  await fractionalMinimum(page);
  return { qty, qtyButtons };
}

/** @param {import("@playwright/test").Page} gallery */
async function fractionalMinimum(gallery) {
  const browser = gallery.context().browser();
  const help = new URL("/help", gallery.url()).href;
  for (const enabled of [false, true]) {
    const context = await browser.newContext({ javaScriptEnabled: enabled });
    const mode = enabled ? "enhanced" : "no JS";
    try {
      const page = await context.newPage();
      await page.goto(help, { waitUntil: "domcontentloaded" });
      const half = page.getByLabel("Example half size (optional)");
      const quarter = page.getByLabel("Example quarter size (optional)");
      const submit = page.getByRole("button", { name: "Check the example ratios" });
      const state = async () => half.evaluate(i => ({
        half: i.value, quarter: i.form.elements.namedItem("quarter_size").value, valid: i.form.checkValidity(),
      }));
      const initial = await state();
      check(mode + " fractional prefills are submittable",
        initial.half === "1.5" && initial.quarter === "0.75" && initial.valid, JSON.stringify(initial));

      if (enabled) {
        // Wait for a real input handler, not for unrelated resources on the page.
        await page.waitForFunction(() => {
          const i = document.querySelector('input[name="half_size"]');
          i.value = i.min;
          i.dispatchEvent(new Event("input", { bubbles: true }));
          return i.previousElementSibling.disabled;
        });
        const less = page.getByRole("button", { name: "Decrease half size" });
        const more = page.getByRole("button", { name: "Increase half size" });
        await half.evaluate(i => {
          i.dataset.edits = "";
          for (const type of ["input", "change"]) i.addEventListener(type, () => { i.dataset.edits += type + " "; });
        });
        await more.click();
        await more.click();
        check("two Increase clicks across the half base keep 2.5", await half.inputValue() === "2.5", await half.inputValue());
        await less.click();
        check("Decrease across the half base keeps 1.5", await half.inputValue() === "1.5", await half.inputValue());
        const nativePageDown = await half.evaluate(i => {
          const native = i.cloneNode();
          native.value = "9.5";
          native.stepDown(10);
          return { value: native.value, valid: native.validity.valid };
        });
        check("clipped native PageDown exposes the engine's permitted step",
          nativePageDown.valid && Number.isInteger(Number(nativePageDown.value) - 0.5) &&
          Number(nativePageDown.value) < 9.5, JSON.stringify(nativePageDown));
        for (const [key, value] of [["PageUp", "9.5"], ["PageDown", nativePageDown.value], ["End", "9.5"], ["Home", "0.5"]]) {
          await half.press(key);
          check("half base " + key + " keeps " + value, await half.inputValue() === value, await half.inputValue());
        }
        await more.click();
        const events = await half.getAttribute("data-edits");
        check("each of the eight half-size edits emits input and change once", events === "input change ".repeat(8), events);

        await quarter.press("Home");
        const larger = page.getByRole("button", { name: "Increase quarter size" });
        await larger.click();
        await larger.click();
        check("two Increase clicks across the quarter base keep 1.25", await quarter.inputValue() === "1.25", await quarter.inputValue());
        await quarter.evaluate(i => {
          const wrapper = document.createElement("span");
          i.before(wrapper);
          wrapper.append(i);
        });
        await quarter.press("End");
        check("End on a wrapped quarter input uses its component's 9.75 endpoint",
          await quarter.inputValue() === "9.75" && await larger.isDisabled(), await quarter.inputValue());
        await quarter.press("PageDown");
        check("unclipped PageDown subtracts ten half steps", await quarter.inputValue() === "4.75", await quarter.inputValue());
        await quarter.press("PageUp");
        check("unclipped PageUp adds ten half steps", await quarter.inputValue() === "9.75", await quarter.inputValue());
        await quarter.evaluate(i => { i.oninput = i.onchange = () => { i.dataset.extraEdit = "yes"; }; });
        await quarter.press("End");
        check("repeating End at the last step keeps Increase disabled and does not emit edits", await larger.isDisabled() && await quarter.inputValue() === "9.75" &&
          await quarter.getAttribute("data-extra-edit") === null, await quarter.inputValue());
        const drawnMax = await quarter.evaluate(i => { const previous = i.max; i.max = "11"; return previous; });
        check("changing max alone sends no edit to refresh the buttons", await larger.isDisabled());
        await quarter.dispatchEvent("input", { bubbles: true });
        check("an input event refreshes Increase against the new maximum", await larger.isEnabled());
        await quarter.evaluate((i, max) => { i.max = max; i.dispatchEvent(new Event("input", { bubbles: true })); }, drawnMax);
      }

      // Never bypass validation on the success path, including in the no-JS context.
      const ready = await state();
      if (ready.valid) {
        const [response] = await Promise.all([
          page.waitForResponse(r => new URL(r.url()).pathname === "/help" && r.request().method() === "POST"),
          submit.click(),
        ]);
        const sent = new URLSearchParams(response.request().postData());
        check(mode + " actual /help POST accepts both sizes", response.status() === 200 &&
          sent.get("half_size") === "1.5" && sent.get("quarter_size") === (enabled ? "9.75" : "0.75"),
          response.status() + " " + sent);
      } else {
        check(mode + " actual /help POST accepts both sizes", false, JSON.stringify(ready));
      }

      if (!enabled) {
        if (ready.valid) {
          await half.press("ArrowUp");
          await quarter.press("ArrowUp");
          const native = await state();
          check("no JS arrow steps use each fractional base and remain submittable",
            native.half === "2.5" && native.quarter === "1.25" && native.valid, JSON.stringify(native));
        }
        // A forged invalid submission is refused by the real handler and is not reformatted.
        await half.evaluate(i => { i.value = "2.00"; i.form.noValidate = true; });
        await quarter.evaluate(i => { i.value = "0.7500"; });
        const [response] = await Promise.all([
          page.waitForResponse(r => new URL(r.url()).pathname === "/help" && r.request().method() === "POST"),
          page.waitForEvent("domcontentloaded"),
          submit.click(),
        ]);
        check("the handler refuses an off-step draft but leaves both typed spellings alone", response.status() === 422 &&
          await half.inputValue() === "2.00" && await quarter.inputValue() === "0.7500", String(response.status()));
      } else {
        // Use a fresh page so neither the POST patch nor the last edited value affects this control.
        await page.goto(help, { waitUntil: "domcontentloaded" });
        await page.waitForFunction(() => {
          const i = document.querySelector('input[name="half_size"]');
          i.value = i.min;
          i.dispatchEvent(new Event("input", { bubbles: true }));
          return i.previousElementSibling.disabled;
        });
        await nativeSpellingControl(half, browser.browserType().name());
        // Reload the server's bounds after the isolated native-spelling controls.
        await page.goto(help, { waitUntil: "domcontentloaded" });
        await page.waitForFunction(() => {
          const i = document.querySelector('input[name="capped_size"]');
          // A synthetic change away from the drawn minimum proves the widget connected.
          i.value = i.max;
          i.dispatchEvent(new Event("input", { bubbles: true }));
          const ready = i.nextElementSibling.disabled;
          i.value = i.min;
          i.dispatchEvent(new Event("input", { bubbles: true }));
          return ready;
        });
        await cappedEnd(page);
      }
      await typedEnd(page, enabled, browser.browserType().name());
    } finally { await context.close(); }
  }
}

/** @param {import("@playwright/test").Page} page */
async function cappedEnd(page) {
  const capped = page.getByLabel("Example capped size (optional)");
  await capped.evaluate(i => {
    i.dataset.edits = "";
    for (const type of ["input", "change"]) i.addEventListener(type, () => { i.dataset.edits += type + " "; });
  });
  await capped.press("End");
  const state = await capped.evaluate(i => ({ value: i.value, edits: i.dataset.edits, valid: i.form.checkValidity() }));
  const submit = page.getByRole("button", { name: "Check the example ratios" });
  if (state.valid) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/help" && r.request().method() === "POST"),
      submit.click(),
    ]);
    const sent = new URLSearchParams(response.request().postData()).get("capped_size");
    check("End on a tolerance-only maximum submits the in-grid value to the handler",
      response.status() === 200 && sent === "0.51" && state.value === "0.51" && state.edits === "",
      JSON.stringify({ ...state, sent, status: response.status() }));
  } else {
    check("End on a tolerance-only maximum submits the in-grid value to the handler", false, JSON.stringify(state));
  }
}

/** @param {import("@playwright/test").Locator} half @param {string} engine */
async function nativeSpellingControl(half, engine) {
  const limits = await half.evaluate(i => {
    const nativeForm = document.createElement("form"), native = document.createElement("input");
    nativeForm.hidden = true;
    const hints = { min: "1.0000000000000004", max: "1.0000000000000009", step: "0.000000000000000003" };
    const old = "1.000000000000000888", mathematical = "1.000000000000000898";
    Object.assign(native, { type: "number", name: "tiny", ...hints });
    document.body.append(nativeForm); nativeForm.append(native);
    let sent;
    nativeForm.onsubmit = e => { e.preventDefault(); sent = new FormData(nativeForm).get("tiny"); };
    native.value = old; nativeForm.requestSubmit(); const admitted = sent === old;
    sent = undefined; native.value = mathematical; nativeForm.requestSubmit(); const rejected = sent === undefined;
    nativeForm.remove();

    const edits = [];
    i.oninput = () => edits.push("input"); i.onchange = () => edits.push("change");
    const key = (key) => i.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
    Object.assign(i, { min: "1e-7", max: "1", step: "1e-7", value: "0.1" }); key("Home");
    const exponent = { text: i.value, edits: edits.splice(0).join(" "), valid: i.validity.valid };
    Object.assign(i, { min: "0.51", max: "1000000.5", step: "1000000", value: "0.5100" });
    let tries = 0;
    // Neither the stale server hint nor a browser-only fallback may authorize an End.
    i.stepDown = () => { tries++; i.value = i.max; };
    try { key("End"); } finally { delete i.stepDown; }
    const refusedFallback = { tries, text: i.value, edits: edits.join(" "), valid: i.validity.valid };
    return { admitted, rejected, exponent, refusedFallback };
  });
  check("native forms distinguish the old tiny spelling from the mathematical endpoint",
    limits.rejected && limits.admitted === (engine !== "firefox"), JSON.stringify(limits));
  check("Home keeps a natively valid exponent spelling", limits.exponent.text === "1e-7" && limits.exponent.valid &&
    limits.exponent.edits === "input change", JSON.stringify(limits.exponent));
  check("End refuses stale hints without trying a tolerance-only native fallback",
    limits.refusedFallback.tries === 0 && limits.refusedFallback.text === "0.5100" &&
    limits.refusedFallback.valid && limits.refusedFallback.edits === "", JSON.stringify(limits.refusedFallback));
}

/** @param {import("@playwright/test").Page} page @param {boolean} enabled @param {string} engine */
async function typedEnd(page, enabled, engine) {
  const url = new URL("/number-end", page.url()).href;
  const cap = engine !== "firefox";
  const ready = (/** @type {string} */ name) => page.waitForFunction(name => {
    const i = document.querySelector(`input[name="${name}"]`);
    const previous = i.value;
    i.value = "";
    i.dispatchEvent(new Event("input", { bubbles: true }));
    const blank = !i.nextElementSibling.disabled && !i.previousElementSibling.disabled;
    i.value = i.min;
    i.dispatchEvent(new Event("input", { bubbles: true }));
    const connected = blank && i.previousElementSibling.disabled;
    i.value = previous;
    return connected;
  }, name);
  const submit = async (/** @type {import("@playwright/test").Locator} */ field) => {
    const [response] = await Promise.all([
      page.waitForResponse(r => r.url() === url && r.request().method() === "POST"),
      page.waitForEvent("domcontentloaded"),
      field.evaluate(i => i.form.requestSubmit()),
    ]);
    return { status: response.status(), post: response.request().postData() };
  };
  if (!enabled) {
    await page.goto(url);
    for (const [name, expected] of [
      ["single", "2000000.01"], ["signed_max", "1000000.45"], ["negative_max", "-1000000.55"],
      ["gauge", "1000000.105"], ["portion", "0.300000000001"], ["capacity", "9999999.5"],
      ["inside", "9999998.5"], ["zero_base", "335545.10"], ["offset_base", "1234567.35"],
    ]) {
      const input = page.getByLabel(name, { exact: true });
      const text = await input.inputValue();
      const sent = await input.evaluate(i => i.validity.valid) ? await submit(input) : null;
      check("the drawn " + name + " is submittable without JavaScript", text === expected &&
        sent?.status === 200 && new URLSearchParams(sent.post).get(name) === expected, JSON.stringify({ text, sent }));
    }
    for (const [name, next] of [["signed_max", "1000000.55"], ["negative_max", "-1000000.45"]]) {
      const input = page.getByLabel(name, { exact: true });
      await input.fill(next);
      check("the next distinct " + name + " is refused by the browser", await input.evaluate(i => i.validity.rangeOverflow));
      await input.evaluate(i => { i.form.noValidate = true; });
      const refused = await submit(input);
      check("the typed handler also refuses the next " + name,
        refused.status === 422 && await input.inputValue() === next, JSON.stringify(refused));
    }
    const refused = page.getByLabel("double", { exact: true });
    await refused.evaluate(i => { i.value = "2000000.00"; i.form.noValidate = true; });
    const bad = await submit(refused);
    check("a plain refusal keeps the submitted spelling and tells the user what to correct",
      bad.status === 422 && bad.post === "double=2000000.00" && await refused.inputValue() === "2000000.00" &&
      await refused.getAttribute("aria-invalid") === "true" && await page.getByText("Enter a number on an allowed step.", { exact: true }).isVisible());
    return;
  }
  for (const [name, start, value, changed] of /** @type {const} */ ([
    ["last", null, "1000000.51", false],
    ["last", "100000051e-2", "100000051e-2", false],
    ["last", "1000000.5100", "1000000.5100", false],
    ["last", "1000000.510000000000001", "1000000.51", true],
    ["last", "0.51", "1000000.51", true],
    ["single", "0.01", "2000000.01", true],
    ["single", "2000000.00", "2000000.01", true],
    ["signed_max", "1000000.35", "1000000.45", true],
    ["negative_max", "-1000000.65", "-1000000.55", true],
    ["double", "2000000.00", "1000000.01", true],
    ["below", null, "0.2", true],
    ["above", null, "0.3", true],
    ["only", null, "0", false],
    ["only", "-0", "0", true],
    ["only", "0.00", "0.00", false],
    ["aligned", null, "1000000.01", false],
    ["aligned", "0.01", "1000000.01", true],
    ["tiny", null, cap ? "1.000000000000000888" : "1.0000000000000004", cap],
  ])) {
    await page.goto(url);
    const field = page.getByLabel(name, { exact: true });
    await ready(name);
    await field.evaluate((i, start) => {
      if (start !== null) i.value = start;
      i.dataset.edits = "";
      i.oninput = i.onchange = e => { i.dataset.edits += e.type + " "; };
    }, start);
    await field.press("End");
    const state = await field.evaluate(i => ({ value: i.value, edits: i.dataset.edits, valid: i.form.checkValidity() }));
    const sent = state.valid ? await submit(field) : null;
    check(`typed End on ${name} from ${start ?? "SSR"}`, sent?.status === 200 &&
      new URLSearchParams(sent.post ?? "").get(name) === value && state.edits === (changed ? "input change " : ""),
    JSON.stringify({ state, sent }));
  }
  await page.goto(url);
  await ready("last");
  const last = page.getByLabel("last", { exact: true });
  await last.evaluate(i => {
    i.max = "2000000.52";
    i.value = "2000000.51";
    i.dataset.edits = "";
    i.oninput = i.onchange = () => { i.dataset.edits += "edit"; };
  });
  await last.press("End");
  check("a still valid but stale endpoint cannot move End backwards after mutation", await last.inputValue() === "2000000.51" &&
    await last.getAttribute("data-edits") === "", await last.inputValue());

  await page.goto(url);
  await ready("below");
  const below = page.getByLabel("below", { exact: true });
  await below.evaluate(i => {
    i.max = "0.2";
    i.dispatchEvent(new Event("input", { bubbles: true }));
    i.dataset.edits = "";
    i.oninput = i.onchange = e => { i.dataset.edits += e.type + " "; };
  });
  await below.press("End");
  await below.press("End");
  const narrowed = await below.evaluate(i => ({ value: i.value, valid: i.validity.valid, edits: i.dataset.edits }));
  const narrowedPost = narrowed.valid ? await submit(below) : null;
  check("End can submit a maximum narrowed to the checked last step", narrowed.value === "0.2" && narrowed.edits === "input change " &&
    narrowedPost?.status === 200 && narrowedPost.post === "below=0.2", JSON.stringify({ narrowed, narrowedPost }));

  await page.goto(url);
  const only = page.getByLabel("only", { exact: true });
  await ready("only");
  await only.evaluate(i => {
    i.max = i.min;
    i.value = "0.5";
    i.dataset.edits = "";
    i.oninput = i.onchange = e => { i.dataset.edits += e.type + " "; };
  });
  await only.press("End");
  check("End selects the checked last point when it is also the minimum",
    await only.inputValue() === "0" && await only.getAttribute("data-edits") === "input change ");
  await only.evaluate(i => { i.value = "0.5"; i.dataset.edits = ""; });
  await only.press("Home");
  const home = await only.evaluate(i => ({ value: i.value, valid: i.validity.valid, edits: i.dataset.edits }));
  const posted = home.valid ? await submit(only) : null;
  check("Home selects the live minimum even when it equals the maximum", home.value === "0" &&
    home.edits === "input change " && posted?.status === 200 && posted.post === "only=0", JSON.stringify({ home, posted }));

  await page.goto(url);
  await ready("signed_max");
  const adjusted = page.getByLabel("signed_max", { exact: true });
  await adjusted.fill("1000000.25");
  check("the End witness names the displayed cap and its reachable grid point", await adjusted.evaluate(i =>
    i.nextElementSibling.dataset.stepEnd === [i.min, i.max, i.step, i.max].join(",")));
  await adjusted.evaluate(i => { i.max = "1000000.44"; });
  await adjusted.press("End");
  check("restoring the old maximum does not revive a stale End hint", await adjusted.inputValue() === "1000000.25");

  await page.goto(url);
  await ready("ordinary");
  const ordinary = page.getByLabel("ordinary", { exact: true });
  await ordinary.press("End");
  check("an app attribute cannot supply the widget's End position",
    await ordinary.inputValue() === "10" && await ordinary.getAttribute("data-step-end") === "0,10,1,2");
  for (const stale of [true, false]) {
    const field = stale ? only : ordinary;
    await field.evaluate(i => { i.min = "0"; i.max = "0.4"; i.step = "0.3"; i.value = ""; });
    await field.press("-");
    const unfinished = await field.evaluate(i => {
      i.dataset.edits = "";
      i.oninput = i.onchange = e => { i.dataset.edits += e.type + " "; };
      return i.validity.badInput && !i.value;
    });
    await field.press("End");
    const kept = await field.evaluate(i => i.validity.badInput && !i.value && i.dataset.edits === "");
    await field.press("1");
    check("refused End keeps the unfinished minus " + (stale ? "with a stale hint" : "after trying an invalid maximum"),
      unfinished && kept && await field.inputValue() === "-1", JSON.stringify({ unfinished, kept, text: await field.inputValue() }));
  }
}
