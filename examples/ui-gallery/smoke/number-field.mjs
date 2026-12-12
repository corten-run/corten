import { base, check, engine, ReportedSmokeFailure } from "./helpers.mjs";
import { watchStepScripts } from "./step-scripts.mjs";

/** @param {import("playwright").Browser} browser */
export async function numberPrefills(browser) {
  const page = await browser.newPage({ javaScriptEnabled: false });
  try {
    await page.goto(base + "/number-prefills");
    const measure = page.getByLabel("Measure", { exact: true });
    const gauge = page.getByLabel("Gauge", { exact: true });
    const wide = page.getByLabel("Wide grid", { exact: true });
    const fine = page.getByLabel("Fine grid", { exact: true });
    const precise = page.getByLabel("Precise grid", { exact: true });
    const nearTwo = page.getByLabel("Near two", { exact: true });
    const zero = page.getByLabel("Zero minimum", { exact: true });
    const sparse = page.getByLabel("Sparse grid", { exact: true });
    check("Float prefills draw valid grid spellings", await measure.inputValue() === "1.5" && await gauge.inputValue() === "1000000.105");
    check("A grid point past browser precision keeps the ordinary spelling", await wide.inputValue() === "1.00000000000");
    check("A large precision change does not replace fixed text with exponent text", await precise.inputValue() === "0.009007199254740991");
    check("The fixed precision boundary still draws an exact grid point", await fine.inputValue() === "0.000000000000000011");
    check("A grid point within the precision limit preserves the f64", await nearTwo.inputValue() === "2.0000000000000002");
    check("Large f32 prefills stay on both the zero-based and sparse grids",
      await zero.inputValue() === "335545.10" && await sparse.inputValue() === "1234567.35");
    const maxima = [["Positive", "1000000.45", "1000000.55"], ["Negative", "-1000000.55", "-1000000.45"]];
    for (const [kind, max] of maxima) {
      for (const mode of ["raw", "widget"]) {
        const input = page.getByLabel(`${kind} maximum, ${mode}`, { exact: true });
        check(`${kind} ${mode} prefills its inclusive maximum`,
          await input.inputValue() === max && await input.getAttribute("max") === max && await input.evaluate(i => i.checkValidity()));
      }
    }
    // Firefox can refuse both the original spelling and the exact grid point.
    if (engine !== "firefox") check("The near-two grid point is natively valid", await nearTwo.evaluate(i => i.checkValidity()));
    const valid = await measure.evaluate(i => i.form.checkValidity());
    check("The untouched stepped floats can submit without JavaScript", valid);
    if (!valid) return;
    const [answer] = await Promise.all([
      page.waitForResponse(r => r.request().method() === "POST" && new URL(r.url()).pathname === "/number-prefills"),
      page.getByRole("button", { name: "Submit" }).click(),
    ]);
    check("The typed gallery handler receives all stored floats, including both maxima",
      answer.status() === 200 && await answer.text() === "Stored values submitted");
    await page.goto(base + "/number-prefills");
    for (const [kind, , next] of maxima) {
      for (const mode of ["raw", "widget"]) {
        const input = page.getByLabel(`${kind} maximum, ${mode}`, { exact: true });
        await input.fill(next);
        check(`${kind} ${mode} rejects the next grid point`, await input.evaluate(i => i.validity.rangeOverflow));
      }
    }
  } finally { await page.close(); }
}

async function endTwice(input, last, events = "input,change") {
  const counts = await input.evaluateHandle(i => {
    const events = [];
    for (const type of ["input", "change"]) i.addEventListener(type, () => events.push(type));
    return events;
  });
  try {
    await input.press("End");
    await input.press("End");
    const value = await input.inputValue();
    const fired = (await counts.jsonValue()).join(",");
    const ok = value === last && fired === events;
    check("End leaves " + last + (events ? " and fires input/change only once" : " without firing input/change"),
      ok, ok ? "" : JSON.stringify({ value, events: fired }));
    return ok;
  } finally { await counts.dispose(); }
}

/** @param {import("playwright").Browser} browser */
export async function integerSteps(browser) {
  const last = "18014398509481993";
  for (const script of [true, false]) {
    const page = await browser.newPage({ javaScriptEnabled: script });
    const scriptReport = script ? watchStepScripts(page, base) : undefined;
    try {
      await page.goto(base + "/integer-steps");
      const copies = page.getByLabel("Copies", { exact: true });
      const serial = page.getByLabel("Serial", { exact: true });
      const volume = page.getByLabel("Volume", { exact: true });
      const near = page.getByLabel("Near-cap value", { exact: true });
      for (const field of [copies, serial, volume, near]) {
        const initial = await field.inputValue();
        await field.fill("");
        check("an empty required number prevents submission", await field.evaluate(i => i.validity.valueMissing && !i.form.checkValidity()));
        await field.fill(initial);
      }
      check("integer inputs advertise reachable maxima", await copies.getAttribute("max") === "100000000" && await serial.getAttribute("max") === last);
      check("the decimal input retains its unaligned native maximum", await volume.getAttribute("max") === "0.9");
      check("the near-step cap remains the original native maximum", await near.getAttribute("max") === "0.3000000001");
      if (script) {
        if (!(await endTwice(volume, "0.75"))) {
          const state = await volume.evaluate(i => ({
            readyState: document.readyState,
            buttonsDisabled: Array.from(i.parentElement?.querySelectorAll("button") ?? [], button => button.disabled),
          }));
          throw new ReportedSmokeFailure("Gallery integer steps: first End failed " + JSON.stringify({ ...state, ...scriptReport?.() }));
        }
        await near.evaluate(i => { i.value = "3e-1"; });
        await endTwice(near, "3e-1", "");
        await near.fill("0.1");
        await endTwice(near, "0.3");
        check("End's decimal target is natively valid", await volume.evaluate(i => i.validity.valid));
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
        await volume.fill("0.9");
        check("the unaligned decimal maximum is natively refused without script", await volume.evaluate(i => i.validity.stepMismatch));
        await volume.fill("0.75");
        await near.fill("0.3");
        await copies.fill("100000001");
        check("an unstepped cap is natively refused", await copies.evaluate(i => i.validity.rangeOverflow));
        await copies.fill("100000000");
        await serial.fill(last);
      }
      const [answer] = await Promise.all([
        page.waitForResponse(r => r.request().method() === "POST" && new URL(r.url()).pathname === "/integer-steps"),
        page.getByRole("button", { name: "Submit" }).click(),
      ]);
      check("the typed handler accepts the exact step endpoints " + (script ? "with script" : "without script"),
        answer.status() === 200 && await answer.text() === "100000000 " + last + " 0.75 0.3 0 0 0 0 0 0");
      if (!script) {
        const refused = await page.request.post(base + "/integer-steps", {
          headers: { origin: base },
          form: {
            copies: "100000000", serial: last, volume: "0.75", near: "0.3000000001",
            fine: "0", rounded: "0", below: "0", walk: "0", native: "0", further: "0",
          },
        });
        check("the typed handler refuses the cap that only looks aligned to the browser", refused.status() === 422);
      }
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

/** @param {import("playwright").Browser} browser */
export async function fineSteps(browser) {
  const url = base + "/integer-steps";
  const last = "0.0000000009999999994";
  for (const script of [true, false]) {
    const page = await browser.newPage({ javaScriptEnabled: script });
    try {
      const fine = page.getByLabel("Fine-grid value", { exact: true });
      const rounded = page.getByLabel("Rounded cap", { exact: true });
      const below = page.getByLabel("Below cap", { exact: true });
      const walk = page.getByLabel("Fine walk", { exact: true });
      const native = page.getByLabel("Native tiny grid", { exact: true });
      const further = page.getByLabel("Further fine grid", { exact: true });
      const alias = "2.0000000000000005e-18", first = "1.0000000000000003e-18";
      const exactAlias = "2.0000000000000006e-18";
      const longer = "1.00000000000000031e-18";
      const bothCaps = "0 0.0000000000000000020000000000000005 0.0000000000000000010000000000000003 0 0 0";
      /** @param {string} name @param {number} status @param {string} [shown] @param {import("playwright").Locator} [field] */
      const submit = async (name, status, shown = "", field = fine) => {
        const key = await field.evaluate(i => i.name);
        const value = await field.inputValue();
        const valid = await field.evaluate(i => i.form.checkValidity());
        check(name + " reaches native submission", valid, value);
        if (!valid) return;
        const [answer] = await Promise.all([
          page.waitForResponse(r => r.request().method() === "POST" && r.url() === url),
          page.waitForEvent("load"),
          page.getByRole("button", { name: "Submit" }).click(),
        ]);
        const posted = new URLSearchParams(answer.request().postData() ?? "").get(key);
        const answerText = status === 200 ? await answer.text() : "";
        check(name + " reaches typed Bounds",
          posted === value && answer.status() === status && (status !== 200 || answerText === "0 18014398509481990 0.25 0 " + shown),
          `${posted}, HTTP ${answer.status()}`);
      };
      if (script) {
        for (const key of ["End", "PageUp"]) {
          await page.goto(url);
          await fine.fill("0.0000000009999999936");
          const counts = await fine.evaluateHandle(input => {
            const events = [];
            for (const type of ["input", "change"]) input.addEventListener(type, () => events.push(type));
            return events;
          });
          await fine.press(key);
          const value = await fine.inputValue();
          await fine.press(key);
          const repeated = await fine.inputValue();
          const fired = (await counts.jsonValue()).join();
          check(key + " selects the last fine step and fires input/change only once",
            Number(value) === Number(last) && repeated === value && fired === "input,change",
            JSON.stringify({ value, repeated, fired }));
          await counts.dispose();
          await submit(key, 200, last + " 0 0 0 0 0");
        }
        await page.goto(url);
        await fine.fill("9.999999994e-10");
        await endTwice(fine, "9.999999994e-10", "");
        await fine.press("PageUp");
        check("Page Up at an equivalent fine endpoint preserves its spelling",
          await fine.inputValue() === "9.999999994e-10" && await page.getByRole("button", { name: "Raise fine-grid value" }).isDisabled());
        await fine.press("PageDown");
        check("Page Down subtracts ten fine steps", Number(await fine.inputValue()) === 9.999999704e-10);
        await page.getByRole("button", { name: "Raise fine-grid value" }).click();
        check("The fine-grid button adds one step", Number(await fine.inputValue()) === 9.999999733e-10);
        await fine.press("ArrowDown");
        check("Arrow Down uses the fine step rather than the native default", Number(await fine.inputValue()) === 9.999999704e-10);
        await page.goto(url);
        await fine.press("PageUp");
        await submit("Page Up from zero adds ten fine steps", 200, "0.000000000000000029 0 0 0 0 0");
        await page.goto(url);
        await fine.fill("0.0000000009999999995");
        await fine.press("PageUp");
        check("Page Up does not move an unsent above-grid draft backwards",
          await fine.inputValue() === "0.0000000009999999995");
        await fine.fill("");
        await fine.pressSequentially("1e");
        const unfinished = await fine.evaluate(i => i.validity.badInput);
        await fine.press("PageUp");
        await fine.press("End");
        check("Fine stepping keeps an unfinished edit",
          unfinished && await fine.evaluate(i => i.validity.badInput));
        for (const key of ["End", "PageUp"]) {
          await page.goto(url);
          for (const [field, cap] of [[rounded, alias], [below, first]]) {
            const events = await field.evaluateHandle(i => {
              const events = [];
              for (const type of ["input", "change"]) i.addEventListener(type, () => events.push(type));
              return events;
            });
            await field.press(key);
            await field.press(key);
            const fired = (await events.jsonValue()).join();
            check(key + " rounds the next exact point only if it fits the cap",
              await field.inputValue() === cap && fired === "input,change", fired);
            await events.dispose();
          }
          await submit(key + " at both alias boundaries", 200, bothCaps, rounded);
          await page.goto(url);
          await further.fill("9.9999999219e-9");
          if (key === "End") await endTwice(further, "9.9999999801e-9");
          else {
            await further.press(key);
            check("Page Up on the 2.91e-17 grid reaches its final point", await further.inputValue() === "9.9999999801e-9");
          }
          await submit(key + " on the 2.91e-17 grid", 200, "0 0 0 0 0 0.0000000099999999801", further);
        }
        await page.goto(url);
        await rounded.fill(exactAlias);
        await below.fill(longer);
        await endTwice(rounded, exactAlias, "");
        await endTwice(below, longer, "");
        await submit("End preserves the exact aliased cap and the longer spelling below it", 200, bothCaps, rounded);
        await page.goto(url);
        for (const point of [first, alias, String(Number("3.0000000000000009e-18"))]) {
          await walk.press("ArrowUp");
          check("Successive Arrow Ups visit each fine step", await walk.inputValue() === point, await walk.inputValue());
        }
        await walk.press("ArrowDown");
        check("Arrow Down returns to the rounded step", await walk.inputValue() === alias);
        await page.getByRole("button", { name: "Next fine step" }).click();
        check("The button advances from the rounded step", Number(await walk.inputValue()) === Number("3.0000000000000009e-18"));
        await walk.fill("2.5e-18");
        await walk.press("ArrowUp");
        check("Arrow Up snaps a between-step draft up", Number(await walk.inputValue()) === Number("3.0000000000000009e-18"));
        await walk.fill("2.5e-18");
        await walk.press("ArrowDown");
        check("Arrow Down snaps a between-step draft down", await walk.inputValue() === alias);
        await submit("Arrow and button movement remains submittable", 200, "0 0 0 0.0000000000000000020000000000000005 0 0", walk);
      } else {
        for (const [value, status, shown] of [
          [last, 200, last],
          ["9.999999994e-10", 200, last],
          ["0.0000000000000000029", 200, "0.0000000000000000029"],
          ["9.999999993e-10", 422, ""],
          ["1e-9", 422, ""],
        ]) {
          await page.goto(url);
          check("The fine grid retains the logical cap separately from the browser hint",
            await fine.getAttribute("data-grid-max") === "1e-9");
          await fine.fill(value);
          await submit("Without script: " + value, status, shown + " 0 0 0 0 0");
        }
        await page.goto(url);
        const nativeGrid = await native.evaluate(i => {
          const probe = i.cloneNode();
          const accepted = Array.from({ length: 91 }, (_, n) => [n + "e-18", "0." + String(n).padStart(18, "0")]).flat()
            .every(value => { probe.value = value; return probe.validity.valid; });
          const rejected = Array.from({ length: 90 }, (_, n) => (10 * n + 5) + "e-19")
            .every(value => { probe.value = value; return probe.validity.stepMismatch; });
          probe.value = "0";
          if (probe.step === "any") return false;
          probe.stepUp();
          return accepted && rejected && probe.valueAsNumber === 1e-18;
        });
        check("The working tiny grid keeps 91 native steps, rejects 90 half steps and steps up", nativeGrid);
        await rounded.fill(exactAlias);
        await below.fill(longer);
        await submit("No-script typed POST keeps the longer spelling and the aliased cap", 200, bothCaps, below);
        await page.goto(url);
        await further.fill("9.9999999801e-9");
        await submit("No-script endpoint on the 2.91e-17 grid", 200, "0 0 0 0 0 0.0000000099999999801", further);
        await page.goto(url);
        await further.fill("9.999999994e-9");
        await submit("No-script off-grid neighbor on the 2.91e-17 grid", 422, "", further);
        await page.goto(url);
        const form = await fine.evaluate(i => Object.fromEntries(Array.from(new FormData(i.form), ([key, value]) => [key, String(value)])));
        for (const [key, value] of [["below", alias], ["rounded", "2e-18"], ["rounded", "2.000000000000001e-18"]]) {
          const refused = await page.request.post(url, { headers: { origin: base }, form: { ...form, [key]: value } });
          check("Typed Bounds still refuses the off-grid or above-cap value " + key + "=" + value, refused.status() === 422);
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
  const offsetSteps = await page.evaluate(() => {
    const input = /** @type {HTMLInputElement} */ (document.getElementById("weight"));
    const more = /** @type {HTMLButtonElement} */ (input.closest("[data-scope=ui-number-field]").querySelectorAll("button")[1]);
    const saved = { min: input.min, max: input.max, step: input.step, value: input.value };
    /** @param {string} min @param {string} step @param {string} value */
    const set = (min, step, value, max = "20.5") => {
      Object.assign(input, { min, max, step, value });
      input.dispatchEvent(new Event("input", { bubbles: true }));
    };
    const read = () => [input.value, input.validity.stepMismatch];
    const home = () => input.dispatchEvent(new KeyboardEvent("keydown", { key: "Home", bubbles: true }));
    try {
      set("0.5", "1", "0.5");
      more.click();
      const afterButton = read();
      set("0.5", "1", "0.5");
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "PageUp", bubbles: true }));
      const afterKey = read();
      set("0.125", "0.5", "0.125");
      more.click();
      const afterDecimal = read();
      set("0", "0.10", "0.9");
      more.click();
      const padded = read();
      set("0.5", "1", "1.5");
      /** @type {string[]} */
      const events = [];
      /** @param {Event} event */
      const count = event => events.push(event.type);
      input.addEventListener("input", count);
      input.addEventListener("change", count);
      try {
        home();
        home(); // Already at the minimum: no second input/change pair.
      } finally {
        input.removeEventListener("input", count);
        input.removeEventListener("change", count);
      }
      const atMinimum = read();
      set("-0.5", "0.10", "0.2");
      home();
      const paddedMinimum = read();
      set("0", "0.1", "0.1", "0.34");
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true }));
      return [afterButton, afterKey, afterDecimal, padded, atMinimum, paddedMinimum, events, read()];
    } finally {
      Object.assign(input, saved);
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
  });
  check("steps, Home and End preserve fractional offsets and trailing zeroes",
    JSON.stringify(offsetSteps) === JSON.stringify([
      ["1.5", false], ["10.5", false], ["0.625", false], ["1.00", false],
      ["0.5", false], ["-0.50", false], ["input", "change"], ["0.3", false],
    ]),
    JSON.stringify(offsetSteps));
  await discount.fill("");
  return { qty, qtyButtons };
}
