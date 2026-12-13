// @ts-check
import { base, check } from "./helpers.mjs";

/** Independent decimal test data, using integer coefficients at a common scale.
 * @param {string} text */
export function decimal(text) {
  const [significand, power = "0"] = text.split("e");
  const [whole, fraction = ""] = significand.split(".");
  return { digits: BigInt(whole + fraction), exponent: Number(power) - fraction.length };
}

/** @param {bigint} digits @param {number} exponent @param {boolean} [scientific] */
export function spell(digits, exponent, scientific = false) {
  if (digits === 0n) return "0";
  const sign = digits < 0n ? "-" : "";
  const text = String(digits < 0n ? -digits : digits);
  if (scientific) return sign + text[0] + "." + (text.slice(1) || "0") + "e" + (exponent + text.length - 1);
  if (exponent >= 0) return sign + text + "0".repeat(exponent);
  const fixed = text.padStart(1 - exponent, "0");
  return sign + fixed.slice(0, exponent) + "." + fixed.slice(exponent);
}

function* cases() {
  for (const step of ["1e-18", "2.9e-18", "2.9e-17", "2.91e-17", "1.0000000000000003e-18", "0.1", "0.25", "0.3333333333333333"]) {
    const { digits, exponent } = decimal(step);
    for (const [start, end, scale] of [[0n, 900n, 1n], [5n, 117n, 10n], [-15n, -2n, 1n]]) {
      const origin = spell(digits * start, exponent, true);
      const cap = spell(digits * end, exponent - (scale === 10n ? 1 : 0), true);
      yield [String(Number(origin)), String(Number(cap)), step];
    }
  }
  yield ["0", "1e-9", "2.9e-18"];
  yield ["0", "0.01", "2.9e-17"];
  yield ["0", "0.01", "2e-18"]; // The penultimate point needs 16 digits.
  yield ["0", "1e-8", "2.91e-17"];
  yield ["-0.013", "0.0075", "0.0010000000000000005"];
  yield ["1e-19", "0.9", "0.1"];
  yield ["0", "2.0000000000000005e-18", "1.0000000000000003e-18"];
  // The first step cancels the minimum. The last step can also shed
  // digits that an adjacent point needs. Include both sides of 18 places.
  for (let e = -15; e >= -20; e--) {
    for (const digits of [29n, 291n]) {
      const scale = e - String(digits).length + 1;
      const step = spell(digits, scale, true);
      yield ["-" + step, "3e" + (e + 1), step];
    }
  }
}

const field = page => page.getByLabel("Grid value", { exact: true });
const post = (page, url, value) => page.request.post(url, { headers: { origin: base }, form: { value } });

export function equal(a, b) {
  if (!a || !b) return a === b;
  const x = decimal(a), y = decimal(b), e = Math.min(x.exponent, y.exponent);
  return x.digits * 10n ** BigInt(x.exponent - e) === y.digits * 10n ** BigInt(y.exponent - e);
}

async function press(input, key, repeat = false) {
  const events = await input.evaluateHandle(i => {
    const trace = [];
    for (const type of ["input", "change"]) i.addEventListener(type, () => trace.push(type));
    return trace;
  });
  await input.press(key);
  const value = await input.inputValue();
  if (repeat) await input.press(key);
  const fired = await events.jsonValue();
  await events.dispose();
  return { value, fired };
}

// The expected decimal and its typed reading are different assertions: a
// rounded string can read as the same float without being the requested step.
async function move(page, grid, draft, key, expected, repeat = false, route = "number-grid") {
  const url = base + "/" + route + "/" + grid;
  await page.goto(url);
  const input = field(page);
  await input.fill(draft);
  const { value, fired } = await press(input, key, repeat);
  const label = grid + " " + key + " from " + draft.slice(0, 42);
  const stayed = draft === expected;
  check(label + " selects " + expected,
    (stayed ? value === draft : equal(value, expected)) && value === await input.inputValue() &&
    fired.join() === (stayed ? "" : "input,change"), JSON.stringify({ value, fired }));
  await submit(page, url, input, label, value, expected);
}

// A null expectation means the form must reach the handler for a refusal.
async function submit(page, url, input, label, value, expected) {
  if (!await input.evaluate(i => i.form.checkValidity())) {
    check(label + " reaches native submission", false, value);
    return;
  }
  const [reply] = await Promise.all([
    page.waitForResponse(r => r.request().method() === "POST" && r.url() === url),
    page.waitForEvent("load"),
    input.evaluate(i => i.form.requestSubmit()),
  ]);
  const sent = new URLSearchParams(reply.request().postData()).get("value");
  const status = expected === null ? 422 : 200;
  check(label + " reaches the typed handler for HTTP " + status, sent === value && reply.status() === status &&
    (expected === null || Number(await reply.text()) === Number(expected)), sent + ", HTTP " + reply.status());
}

export async function numberGridSweep(browser) {
  const js = await browser.newPage(), bare = await browser.newPage({ javaScriptEnabled: false });
  try {
    for (const [min, max, step] of cases()) {
      const grid = [min, max, step].join("/");
      const url = base + "/number-grid/" + grid;
      const [origin, cap, gap] = [min, max, step].map(decimal);
      const e = Math.min(origin.exponent, gap.exponent, cap.exponent) - 1;
      const at = n => n.digits * 10n ** BigInt(n.exponent - e);
      const lo = at(origin), hi = at(cap), stride = at(gap);
      let last = lo + (hi - lo) / stride * stride;
      if (Number(spell(last + stride, e, true)) === Number(max)) last += stride;
      const pageStart = last - 2n * stride >= lo ? last - 2n * stride : lo;
      for (const [key, start] of [["End", lo], ["PageUp", pageStart], ["ArrowUp", last - stride]]) {
        await move(js, grid, spell(start, e, true), key, spell(last, e), true);
      }
      // Consecutive steps through zero, and both spellings of an interior point.
      for (const start of new Set([spell(lo + stride, e), spell(lo + stride, e, true)])) {
        for (const [key, count] of [["ArrowUp", 1n], ["PageUp", 10n], ["ArrowDown", -1n], ["PageDown", -10n]]) {
          const n = lo + (1n + count) * stride;
          await move(js, grid, start, key, spell(n < lo ? lo : n > last ? last : n, e));
        }
      }
      for (const [kind, value] of [["off grid", lo + stride / 2n], ["above cap", hi + stride], ["below min", lo - stride]]) {
        const text = spell(value, e, true);
        const response = await post(bare, url, text);
        check(grid + " typed POST refuses " + kind, response.status() === 422, text + ", HTTP " + response.status());
      }
    }
    await regressions(js);
    await negativeCaps(js, bare);
    await edits(js);
    await resetThenStep(js);
    await singles(js);
    await walk(js);
    await aliases(js);
    await withoutScript(bare);
  } finally {
    await js.close();
    await bare.close();
  }
}

async function regressions(page) {
  const subnormal = "0/4.4e-323/5e-324";
  const fine = "0/1e-9/2.9e-18";
  const near = "0/2.0000000000000005e-18/1.0000000000000003e-18";
  const below = "0/2e-18/1.0000000000000003e-18";
  const further = "0/1e-8/2.91e-17";
  const dense = "0/1e-16/1.0000000000000003e-18";
  const negative = "-0.01/-0.0010000000000000002/0.001";
  const high = "1000/1006.45/0.10000000000000002";
  for (const key of ["End", "PageUp"]) {
    for (const [grid, draft, expected] of [
      [subnormal, "0", "4.5e-323"],
      [subnormal, "4.5e-323", "4.5e-323"],
      ["0.25/0.9/0.5", "0.25", "0.75"],
      [fine, "0.0000000009999999936", "9.999999994e-10"],
      [fine, "9.999999994e-10", "9.999999994e-10"],
      [further, "9.9999999219e-9", "9.9999999801e-9"],
      [near, "0", "2.0000000000000006e-18"],
      [below, "0", "1.0000000000000003e-18"],
      [negative, "-0.01", "-0.002"],
      ["-2.9e-18/3e-17/2.9e-18", "0", "2.9e-17"],
      ["-0.013/0.0075/0.0010000000000000005", "0.00600000000000001", "0.00700000000000001"],
      ["1.0000000000000002/1.15/0.09999999999999995", "1.0000000000000002", "1.10000000000000015"],
      [high, "1006.3", "1006.40000000000000128"],
      [high, "1006.4", "1006.4"],
    ]) await move(page, grid, draft, key, expected, true);
  }
  for (const args of [
    [fine, "0", "PageUp", "2.9e-17"],
    [fine, "9.999999994e-10", "PageDown", "9.999999704e-10"],
    [near, "2.0000000000000006e-18", "End", "2.0000000000000006e-18"],
    [below, "1.00000000000000031e-18", "End", "1.00000000000000031e-18"],
    [dense, "2.5e-18", "ArrowUp", "3.0000000000000009e-18"],
    [dense, "2.5e-18", "ArrowDown", "2.0000000000000006e-18"],
    [negative, "-0.002", "ArrowUp", "-0.002"],
    ["1/10/0.5", "0.0000000000000000002e19", "ArrowUp", "2.5"],
    ["0/1/3e-18", "0.009999999999999999", "PageUp", "0.010000000000000029"],
    ["1/1e39/1e21", "1", "PageUp", "10000000000000000000001"],
    ["0/1/1e-42", "0", "End", "0.0001701411834604692"],
    ["1/1000/1e-22", "12", "End", "1000"],
    ["1/1000/1e-22", "12", "Home", "1"],
    ["1e-19/0.9/0.1", "0", "Home", "1e-19"],
  ]) await move(page, ...args);
  for (const key of ["ArrowUp", "PageUp"]) {
    const start = "-0.0000000000000000002e16";
    await move(page, negative, start, key, start);
  }
  for (const max of ["0.01", "9e-17"]) {
    for (const start of ["0.0000000000000000003e1", "3e-18"]) {
      for (const [key, expected] of [["ArrowUp", "5e-18"], ["PageUp", "2.3e-17"], ["ArrowDown", "1e-18"], ["PageDown", "1e-18"]]) {
        await move(page, "1e-18/" + max + "/2e-18", start, key, expected);
      }
    }
  }
  for (const [key, expected] of [["ArrowDown", "9007199254740990"], ["PageDown", "9007199254740981"]]) {
    await move(page, "0/9007199254740991/1", "9007199254740990.5", key, expected, false, "integer-grid");
  }
  // Both drafts round to -2 as a Number. Each must snap to -2, not past it.
  await move(page, "-5/5/1", "-2.00000000000000001", "ArrowUp", "-2", false, "integer-grid");
  await move(page, "-5/5/1", "-1.99999999999999999", "ArrowDown", "-2", false, "integer-grid");
  for (const [grid, bad] of [[subnormal, "5e-323"], [near, "2.000000000000001e-18"], [near, "2e-18"], [below, "2.0000000000000005e-18"],
    [fine, "1e-9"], [fine, "9.999999993e-10"], [further, "9.999999994e-9"], [negative, "-0.001"]]) {
    check(grid + " still rejects " + bad, (await post(page, base + "/number-grid/" + grid, bad)).status() === 422);
  }
}

async function negativeCaps(js, bare) {
  const below = "-0.0010000000000000002";
  // The two binary64 neighbors of -0.001, the point itself and two finer grids.
  // Repeating the key at the scripted endpoint must not emit a second change.
  for (const [min, cap, step, prior, last, next] of [
    ["-0.01", below, "0.001", "-0.003", "-0.002", "-0.001"],
    ["-0.01", "-0.001", "0.001", "-0.002", "-0.001", "0"],
    ["-0.01", "-0.0009999999999999998", "0.001", "-0.002", "-0.001", "0"],
    ["-0.001000000000000008", below, "2e-18", "-0.001000000000000004", "-0.001000000000000002", "-0.001"],
    ["-0.001000000000000004", below, "1e-18", "-0.001000000000000002", "-0.001000000000000001", "-0.001"],
  ]) {
    const grid = [min, cap, step].join("/");
    const url = base + "/number-grid/" + grid;
    await move(js, grid, prior, "ArrowUp", last, true);
    for (const key of ["PageUp", "End"]) await move(js, grid, min, key, last, true);
    check(grid + " refuses the next step " + next, (await post(js, url, next)).status() === 422);

    // Without script the browser rounds the lower cap toward zero. Check
    // the value it actually sends, not just a POST made by the test.
    await bare.goto(url);
    const input = field(bare);
    check(grid + " keeps its native maximum", await input.getAttribute("max") === cap);
    await input.fill(last);
    await input.press("ArrowUp");
    await submit(bare, url, input, grid + " native ArrowUp", "-0.001", cap === below ? null : "-0.001");
  }

  // A tighter max that excludes -0.001 also excludes the exponent spelling
  // in Chromium and WebKit. Both spellings must reach the handler unchanged.
  const url = base + "/number-grid/-0.01/" + below + "/0.001";
  for (const page of [bare, js]) {
    for (const text of ["-0.0019999999999999999", "-0.0000000000000000019999999999999999e15"]) {
      await page.goto(url);
      const input = field(page);
      await input.fill(text);
      const label = (page === bare ? "Without" : "With") + " script, submit " + text;
      await submit(page, url, input, label, text, "-0.002");
    }
  }
}

async function edits(page) {
  const url = base + "/number-grid/0/1e-9/2.9e-18";
  await page.goto(url);
  const input = field(page);
  const more = page.getByRole("button", {name: "Raise grid value"});
  const hints = await input.evaluate(i => [i.min, i.max, i.step]);
  await input.press("End");
  check("Increase stops at the last point below the cap", await more.isDisabled());
  await input.press("PageDown");
  await more.click();
  check("The fine-grid button adds one step", equal(await input.inputValue(), "9.999999733e-10"));
  await input.press("ArrowDown");
  check("Arrow Down takes one fine step", equal(await input.inputValue(), "9.999999704e-10"));
  await input.fill("0.0000000009999999995");
  await input.press("PageUp");
  check("Page Up never lowers an above-grid draft and manual input restores native validation",
    await input.inputValue() === "0.0000000009999999995" && await input.evaluate((i, [min, max, step]) =>
      i.min === min && i.max === max && i.step === step, hints));
  await input.press("End");
  check("A cancelled reset keeps the selected point valid and leaves its hints alone", await input.evaluate(async i => {
    const { value, min, max, step } = i;
    if (!i.validity.valid) return false;
    i.form.addEventListener("reset", e => e.preventDefault(), { once: true });
    i.form.reset();
    await new Promise(resolve => setTimeout(resolve, 0));
    return i.validity.valid && i.value === value && i.min === min && i.max === max && i.step === step;
  }));
  await input.evaluate(i => i.form.reset());
  await page.waitForFunction(([min, max, step]) => {
    const i = document.querySelector("input");
    return i.min === min && i.max === max && i.step === step;
  }, hints);
  check("Reset restores the native grid and original value", Number(await input.inputValue()) === 0);
  await input.fill("");
  await input.pressSequentially("1e");
  const unfinished = await input.evaluate(i => i.validity.badInput);
  for (const key of ["PageUp", "End", "ArrowDown"]) await input.press(key);
  check("An unfinished number isn't a blank step from zero", unfinished && await input.evaluate(i => i.validity.badInput));
  await input.fill("0");
  for (const condition of ["cancelled", "disabled", "readonly"]) {
    const result = await input.evaluate((i, condition) => {
      if (condition === "cancelled") window.addEventListener("keydown", e => e.preventDefault(), {capture: true, once: true});
      else i.setAttribute(condition, "");
      const edits = [];
      for (const type of ["input", "change"]) i.addEventListener(type, () => edits.push(type));
      i.dispatchEvent(new KeyboardEvent("keydown", {key: "ArrowUp", bubbles: true, cancelable: true}));
      if (condition !== "cancelled") i.parentElement.lastElementChild.click();
      i.removeAttribute(condition);
      return [i.value, edits.length];
    }, condition);
    check(condition + " prevents edits", result[0] === "0" && result[1] === 0);
  }
  await input.press("End");
  // The changed grid has no server endpoint. Allow its new last point only
  // if the native input accepts it with the app's actual hints.
  const expected = await input.evaluate((i, [min, , step]) => {
    i.max = "5e-10";
    const ref = i.cloneNode();
    Object.assign(ref, { min, step, value: "0.0000000004999999997" });
    return ref.validity.valid ? ref.value : i.value;
  }, hints);
  const after = await press(input, "ArrowDown");
  check("An app's new maximum supersedes the endpoint and survives stepping",
    equal(after.value, expected) && await input.evaluate((i, step) => i.max === "5e-10" && i.step === step, hints[2]), after.value);
  await page.goto(url);
  await input.press("End");
  await input.evaluate(i => { i.step = "1e-10"; i.min = "1e-10"; });
  await input.fill("3e-10");
  check("Editing does not undo an app's replacement step or minimum",
    await input.evaluate(i => i.step === "1e-10" && i.min === "1e-10"));
  await page.goto(base + "/number-grid/0/1e-16/1.0000000000000003e-18");
  for (const expected of ["1.0000000000000003e-18", "2.0000000000000006e-18", "3.0000000000000009e-18"]) {
    await input.press("ArrowUp");
    check("Successive arrows visit " + expected, equal(await input.inputValue(), expected));
  }
  await input.fill("2.0000000000000005e-18");
  await more.click();
  check("A button also advances from a rounded step", equal(await input.inputValue(), "3.0000000000000009e-18"));
  const refused = await page.goto(base + "/number-grid/1e-100/1/1");
  check("Gallery refuses an unverifiable prefill before offering the form",
    refused?.status() === 400 && await page.getByRole("button", {name: "Submit"}).count() === 0);
}

async function resetThenStep(page) {
  const url = base + "/number-grid/0/1e-9/2.9e-18";
  const input = field(page);
  const expected = "0.0000000009999999994";
  for (const [action, start] of [
    ["Increase", "fresh"], ["End", "fresh"], ["End", "selected"],
    ["End", "unchanged"], ["PageUp", "unchanged"], ["ArrowUp", "unchanged"],
  ]) {
    await page.goto(url);
    if (start !== "fresh") await input.press("End");
    const unchanged = start === "unchanged";
    const label = "Reset (" + start + ") immediately followed by " + action;
    const fired = await input.evaluate(async (i, { action, unchanged }) => {
      const events = [];
      for (const type of ["input", "change"]) i.addEventListener(type, () => events.push(type));
      // Exercise both moving back to the endpoint and reasserting it without an edit.
      i.defaultValue = unchanged ? i.value : "0.0000000009999999965";
      i.form.reset();
      if (action === "Increase") i.form.querySelector("[data-ref=increase]").click();
      else i.dispatchEvent(new KeyboardEvent("keydown", { key: action, bubbles: true, cancelable: true }));
      await new Promise(resolve => setTimeout(resolve, 0));
      return events;
    }, { action, unchanged });
    const value = await input.inputValue();
    check(label + (unchanged ? " keeps the endpoint without edits" : " selects the endpoint with one edit"),
      value === expected && fired.join() === (unchanged ? "" : "input,change") &&
      await page.getByRole("button", { name: "Raise grid value" }).isDisabled(),
      JSON.stringify({ value, fired }));
    await submit(page, url, input, label, value, expected);
  }
  await page.goto(url);
  const step = await input.getAttribute("step");
  await input.press("End");
  check("Reset to the same text without another step restores the native step", await input.evaluate(async (i, step) => {
    i.defaultValue = i.value;
    i.form.reset();
    await new Promise(resolve => setTimeout(resolve, 0));
    return i.value === i.defaultValue && i.step === step;
  }, step));
}

// The prefill handler also checks the original binary32 bits for each field.
async function singles(page) {
  const url = base + "/number-prefills";
  await page.goto(url);
  const stored = async () => {
    const form = await page.locator("form").evaluate(f => Object.fromEntries(new FormData(f)));
    const response = await page.request.post(url, { headers: { origin: base }, form });
    return response.status() === 200;
  };
  for (const [label, draft, key, expected] of [
    ["Gauge", "1000000", "ArrowUp", "1000000.105"],
    ["Gauge", "1000000.09374999999", "ArrowUp", "1000000.105"],
    ["Positive maximum, widget", "", "End", "1000000.45"],
    ["Positive maximum, widget", "1000000.46874999999", "End", "1000000.46874999999"],
    ["Positive maximum, widget", "1000000.40625000001", "End", "1000000.40625000001"],
    ["Positive maximum, widget", "1000000.40625", "End", "1000000.45"],
    ["Negative maximum, widget", "", "End", "-1000000.55"],
    ["Negative maximum, widget", "-1000000.59374999999", "End", "-1000000.59374999999"],
    ["Negative maximum, widget", "-1000000.53125000001", "End", "-1000000.53125000001"],
  ]) {
    const input = page.getByLabel(label, { exact: true });
    await input.fill(draft);
    const stayed = draft === expected;
    if (stayed) check(draft + " already posts as the stored f32", await stored());
    const { value, fired } = await press(input, key);
    check(label + " " + key + " from " + draft + " selects the stored f32 without false events",
      (stayed ? value === draft : equal(value, expected)) && fired.join() === (stayed ? "" : "input,change") &&
      await stored(), JSON.stringify({ value, fired }));
  }
}

// The same rule applies before, on and after the old 64-point cutoff.
// Check the actual decimal at every index, not just the rounded float.
async function walk(page) {
  const stride = 10000000000000002n;
  for (const [min, cap, steps] of [[10, "10.45", 4], [1000, "1006.35", 63], [1000, "1006.45", 64]]) {
    const url = base + "/number-grid/" + min + "/" + cap + "/0.10000000000000002";
    await page.goto(url);
    const input = field(page);
    for (const direction of [1, -1]) {
      const key = direction === 1 ? "ArrowUp" : "ArrowDown";
      for (let i = 1; i <= steps; i++) {
        const index = direction === 1 ? i : steps - i;
        const expected = spell(BigInt(min) * 10n ** 17n + BigInt(index) * stride, -17);
        await input.press(key);
        const value = await input.inputValue();
        const reply = await post(page, url, value);
        check(key + " to step " + index + " below " + cap, equal(value, expected) &&
          await input.evaluate(i => i.validity.valid) && reply.status() === 200, value);
      }
    }
  }
}

async function aliases(js) {
  const input = field(js);
  const url = parts => base + "/number-grid/" + parts.join("/");
  for (const whole of [-2n, -1n, 1n, 2n]) {
    for (const spacing of [1n, 3n]) {
      const origin = whole * 10n ** 17n;
      const points = Array.from({length: 81}, (_, i) => Number(spell(origin + BigInt(i) * spacing, -17)));
      const at = url([String(whole), spell(origin + 80n * spacing, -17), spell(spacing, -17)]);
      for (const [key, count] of /** @type {const} */ ([["ArrowUp", 1], ["ArrowDown", -1], ["PageUp", 10], ["PageDown", -10]])) {
        await js.goto(at);
        if (count < 0) await input.press("End");
        const ordered = count < 0 ? points.toReversed() : points;
        let expected = ordered[0];
        for (;;) {
          const next = ordered.findIndex(n => count > 0 ? n > expected : n < expected);
          if (next !== -1) expected = ordered[Math.min(next + Math.abs(count) - 1, ordered.length - 1)];
          await input.press(key);
          const sent = await input.inputValue();
          const reply = await js.request.post(at, {headers: {origin: base}, form: {value: sent}});
          check(whole + " by " + spacing + "e-17 " + key + " reaches " + expected,
            reply.status() === 200 && Number(await reply.text()) === expected, sent);
          if (next === -1) break; // also pressed once at the true endpoint
        }
      }
    }
  }
  for (const e of [-40, -41, -60]) {
    const at = url(["0", "1", "1e" + e]);
    await js.goto(at);
    await input.press("End");
    await input.press("PageUp");
    const sent = await input.inputValue();
    const reply = await post(js, at, sent);
    check("End stays within the typed reconstruction limit for 1e" + e,
      reply.status() === 200 && equal(sent, spell(2n ** 127n - 1n, e)) && (await post(js, at, "1")).status() === 422, sent);
  }
  for (const s of ["1e-22", "3e-25"]) {
    const at = url(["1", "2", s]);
    await js.goto(at);
    await input.press("End");
    await input.press("ArrowUp");
    const sent = await input.inputValue();
    check("A large coefficient does not disable the grid by " + s,
      Number(sent) === 2 && (await post(js, at, sent)).status() === 200, sent);
  }
}

async function withoutScript(page) {
  const input = field(page);
  await page.goto(base + "/number-grid/0/9e-17/1e-18");
  const nativeGrid = await input.evaluate(i => {
    const probe = i.cloneNode();
    const accepted = Array.from({ length: 91 }, (_, n) => [n + "e-18", "0." + String(n).padStart(18, "0")]).flat()
      .every(value => { probe.value = value; return probe.validity.valid; });
    const rejected = Array.from({ length: 90 }, (_, n) => (10 * n + 5) + "e-19")
      .every(value => { probe.value = value; return probe.validity.stepMismatch; });
    probe.value = "0";
    probe.stepUp();
    return accepted && rejected && probe.valueAsNumber === 1e-18;
  });
  check("The working tiny grid keeps 91 native steps, rejects 90 half steps and steps up", nativeGrid);
  for (const [grid, values] of [
    ["0/1e-9/2.9e-18", ["0.0000000000000000029", "9.999999994e-10", "0.0000000009999999994", "9.999999993e-10", "1e-9"]],
    ["0/1e-8/2.91e-17", ["9.9999999801e-9", "9.999999994e-9"]],
    ["0/2.0000000000000005e-18/1.0000000000000003e-18", ["2.0000000000000006e-18"]],
    ["0/2e-18/1.0000000000000003e-18", ["1.00000000000000031e-18"]],
    ["1e-19/0.9/0.1", ["0.0"]],
  ]) {
    const url = base + "/number-grid/" + grid;
    await page.goto(url);
    const [min, max, step] = grid.split("/").map(text => {
      const { digits, exponent } = decimal(text);
      return spell(digits, exponent);
    });
    check(grid + " has main's native attributes", await input.evaluate((i, hints) =>
      i.min === hints[0] && i.max === hints[1] && i.step === hints[2], [min, max, step]));
    for (const value of values) {
      await input.fill(value);
      const same = await input.evaluate((i, hints) => {
        const ref = document.createElement("input");
        Object.assign(ref, { type: "number", min: hints[0], max: hints[1], step: hints[2], value: i.value });
        return i.validity.valid === ref.validity.valid;
      }, [min, max, step]);
      check(grid + " without script has native validity for " + value, same);
    }
  }
}
