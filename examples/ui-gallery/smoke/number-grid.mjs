// @ts-check
import { base, check } from "./helpers.mjs";

/** Independent decimal test data, using integer coefficients at a common scale.
 * @param {string} text */
function decimal(text) {
  const [significand, power = "0"] = text.split("e");
  const [whole, fraction = ""] = significand.split(".");
  return { digits: BigInt(whole + fraction), exponent: Number(power) - fraction.length };
}

/** @param {bigint} digits @param {number} exponent @param {boolean} [scientific] */
function spell(digits, exponent, scientific = false) {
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

/** @param {import("playwright").Browser} browser */
export async function numberGridSweep(browser) {
  const js = await browser.newPage(), bare = await browser.newPage({ javaScriptEnabled: false });
  try {
    for (const [min, max, step] of cases()) {
      const url = base + "/number-grid/" + [min, max, step].map(encodeURIComponent).join("/");
      const [origin, cap, gap] = [min, max, step].map(decimal);
      const e = Math.min(origin.exponent, gap.exponent, cap.exponent) - 1;
      /** @param {ReturnType<typeof decimal>} n */
      const at = n => n.digits * 10n ** BigInt(n.exponent - e);
      const lo = at(origin), hi = at(cap), stride = at(gap);
      // The exact arithmetic decides the expected draft. Only the typed POST
      // decides whether a spelling and point are accepted by Corten.
      let last = lo + (hi - lo) / stride * stride;
      if (Number(spell(last + stride, e, true)) === Number(max)) last += stride;
      const previous = last - stride;
      const pageStart = last - 2n * stride >= lo ? last - 2n * stride : lo;
      const name = `[${min}, ${max}] step ${step}`;

      /** @param {import("playwright").Page} page @param {string} action @param {string} expected @param {string} input */
      const submit = async (page, action, expected, input) => {
        const field = page.getByLabel("Grid value", { exact: true });
        const valid = await field.evaluate(i => i.form.checkValidity());
        if (!valid) {
          check(name + " " + action + " reaches typed POST", false, input);
          return;
        }
        const [response] = await Promise.all([
          page.waitForResponse(r => r.url() === url && r.request().method() === "POST"),
          page.waitForEvent("load"),
          page.getByRole("button", { name: "Submit" }).click(),
        ]);
        const sent = new URLSearchParams(response.request().postData() ?? "").get("value");
        const body = response.status() === 200 ? await response.text() : "";
        check(name + " " + action + " reaches typed POST",
          sent === input && response.status() === 200 && Number(body) === Number(expected),
          `sent ${sent}, HTTP ${response.status()}, got ${body}, expected ${expected}`);
      };

      for (const [key, start] of [["End", lo], ["PageUp", pageStart], ["ArrowUp", previous]]) {
        await js.goto(url);
        const field = js.getByLabel("Grid value", { exact: true });
        await field.fill(spell(BigInt(start), e, true));
        await field.press(String(key));
        await submit(js, String(key), spell(last, e, true), await field.inputValue());
      }
      if (lo === -stride) {
        for (const [key, target] of [["End", last], ["PageUp", last], ["ArrowUp", stride]]) {
          await js.goto(url);
          const field = js.getByLabel("Grid value", { exact: true });
          await field.fill("0");
          await field.press(String(key));
          await submit(js, key + " from zero", spell(BigInt(target), e, true), await field.inputValue());
        }
      }
      // Each key starts from the same interior draft. Check direction independently
      // of native validity, for both fixed and exponent text on every generated grid.
      await js.goto(url);
      const field = js.getByLabel("Grid value", { exact: true });
      for (const start of [spell(lo + stride, e), spell(lo + stride, e, true)]) {
        for (const [key, sign] of /** @type {const} */ ([["ArrowUp", 1], ["PageUp", 1], ["ArrowDown", -1], ["PageDown", -1]])) {
          await field.fill(start);
          await field.press(key);
          const end = await field.inputValue();
          check(name + " " + key + " direction from " + start, !!end && sign * (Number(end) - Number(start)) >= 0, end);
        }
      }
      for (const value of new Set([spell(last, e), spell(last, e, true), String(Number(spell(last, e, true)))])) {
        await bare.goto(url);
        await bare.getByLabel("Grid value", { exact: true }).fill(value);
        await submit(bare, "without script " + value, value, value);
      }
      await bare.goto(url);
      await submit(bare, "untouched without script", min, await bare.getByLabel("Grid value", { exact: true }).inputValue());
      for (const [kind, value] of [["off grid", lo + stride / 2n], ["above cap", hi + stride], ["below min", lo - stride]]) {
        const text = spell(BigInt(value), e, true);
        const response = await bare.request.post(url, { headers: { origin: base }, form: { value: text } });
        check(name + " typed POST refuses " + kind, response.status() === 422, `${text}, HTTP ${response.status()}`);
      }
    }
    await gridSpelling(js, bare);
    await interiorSteps(js, bare);
    await nativeKeys(js, bare);
    await fallbackSweep(js, bare);
  } finally {
    await js.close();
    await bare.close();
  }
}

/** Exact decimal fixtures, independent of the rendered hints. Compare the actual
 * form bodies as well as the binary64 readings returned by the typed handler.
 * @param {import("playwright").Page} js @param {import("playwright").Page} bare */
async function interiorSteps(js, bare) {
  for (const [grid, start, expected] of [
    ["-0.013/0.0075/0.0010000000000000005", "0.00600000000000001", "0.00700000000000001"],
    ["0/1/3e-18", "0.009999999999999999", "0.010000000000000029"],
  ]) {
    const url = base + "/number-grid/" + grid;
    for (const page of [js, bare]) {
      await page.goto(url);
      const field = page.getByLabel("Grid value", {exact: true});
      await field.fill(page === js ? start : expected);
      if (page === js) await field.press("PageUp");
      const label = grid + (page === js ? " PageUp from " + start : " without script");
      if (!await field.evaluate(i => i.form.checkValidity())) {
        check(label + " is submittable", false, await field.inputValue());
        continue;
      }
      const [reply] = await Promise.all([
        page.waitForResponse(r => r.request().method() === "POST" && r.url() === url),
        page.getByRole("button", {name: "Submit"}).click(),
      ]);
      const sent = new URLSearchParams(reply.request().postData() ?? "").get("value");
      check(label + " submits " + expected,
        sent === expected && reply.status() === 200 && Number(await reply.text()) === Number(expected),
        sent + ", HTTP " + reply.status());
    }
  }
}

/** Compare with the same engine's unenhanced field, including its event order and spelling.
 * @param {import("playwright").Page} js @param {import("playwright").Page} bare */
async function nativeKeys(js, bare) {
  for (const [grid, draft, key, cancel] of /** @type {const} */ ([
    ["0.25/0.9/0.5", "0.25", "ArrowUp", true],
    ["0.25/0.9/0.5", "0.75", "ArrowDown", true],
    ["0.25/0.9/0.5", "", "ArrowDown", false],
    ["0/2/0.01", "0.99", "ArrowUp", false],
    ["0/2/0.25", "0.25", "ArrowUp", false],
    ["0/2/0.25", "0.250", "ArrowUp", false],
    ["1e-18/9e-17/2e-18", "0.0000000000000000003e1", "ArrowUp", true],
  ])) {
    const results = [];
    await js.goto(base + "/number-grid/" + grid);
    const widget = js.getByLabel("Grid value", {exact: true});
    await widget.evaluate(i => {
      const native = document.createElement("input");
      Object.assign(native, {id: "native", type: "number", min: i.min, max: i.max, step: i.step, defaultValue: i.defaultValue});
      document.body.append(native);
    });
    for (const field of [js.locator("#native"), widget]) {
      await field.fill(draft);
      const trace = await field.evaluateHandle((i, cancel) => {
        const events = /** @type {string[]} */ ([]);
        if (cancel) window.addEventListener("keydown", e => e.preventDefault(), {capture: true, once: true});
        window.addEventListener("keydown", e => events.push("cancelled:" + e.defaultPrevented), {once: true});
        for (const type of ["input", "change"]) i.addEventListener(type, e => events.push(type + ":" + e.isTrusted));
        return events;
      }, cancel);
      await field.press(key);
      results.push(JSON.stringify([await field.inputValue(), await trace.jsonValue()]));
      await trace.dispose();
    }
    check(grid + " native " + key + " from " + JSON.stringify(draft) + (cancel ? " (cancelled)" : ""),
      results[0] === results[1], results.join(" vs "));
  }
  for (const key of ["Home", "End"]) {
    const url = base + "/number-grid/1/1000/1e-22";
    for (const page of [bare, js]) {
      await page.goto(url);
      const field = page.getByLabel("Grid value", {exact: true});
      await field.fill("12");
      if (key === "End") await field.press("ArrowLeft");
      await field.press(key);
      await field.press("3");
      const [reply] = await Promise.all([
        page.waitForResponse(r => r.request().method() === "POST" && r.url() === url),
        page.getByRole("button", {name: "Submit"}).click(),
      ]);
      const sent = new URLSearchParams(reply.request().postData() ?? "").get("value");
      check(key + " positions the caret on a manual grid " + (page === js ? "with script" : "without script"),
        sent === (key === "Home" ? "312" : "123") && reply.status() === 200, String(sent));
    }
  }
}

/** @param {import("playwright").Page} js @param {import("playwright").Page} bare */
async function gridSpelling(js, bare) {
  // Keep the typed checks on the native differential's grid. Raising only
  // the cap makes the last point need more than 15 significant digits:
  // now the widget must step from either spelling of the same reading.
  const native = base + "/number-grid/1e-18/9e-17/2e-18";
  const url = base + "/number-grid/1e-18/0.01/2e-18";
  const post = (/** @type {string} */ value) => bare.request.post(native, {headers: {origin: base}, form: {value}});
  await js.goto(url);
  check("The fine spelling control has a lost point", await js.locator("input").getAttribute("data-grid-step") === "2e-18");
  const long = "0.0000000000000000003e1";
  for (const start of [long, "3e-18"]) {
    check("Typed grid accepts " + start, (await post(start)).status() === 200);
    for (const [key, expected] of [["ArrowUp", "5e-18"], ["PageUp", "2.3e-17"], ["ArrowDown", "1e-18"], ["PageDown", "1e-18"]]) {
      await js.goto(url);
      const field = js.getByLabel("Grid value", {exact: true});
      await field.fill(start);
      await field.press(key);
      const sent = await field.inputValue();
      if (!await field.evaluate(i => i.validity.valid)) {
        check(start + " " + key + " reaches the handler", false, sent);
        continue;
      }
      const [reply] = await Promise.all([
        js.waitForResponse(r => r.request().method() === "POST" && r.url() === url),
        js.getByRole("button", {name: "Submit"}).click(),
      ]);
      check(start + " " + key + " submits " + expected,
        Number(sent) === Number(expected) && reply.status() === 200 && Number(await reply.text()) === Number(expected), sent);
    }
  }
  check("Typed grid still refuses 2e-18", (await post("2e-18")).status() === 422);
  const refused = await bare.goto(base + "/number-grid/1e-100/1/1");
  check("Gallery refuses an unverifiable prefill before offering the form",
    refused?.status() === 400 && await bare.getByRole("button", {name: "Submit"}).count() === 0);
}

/** Exercise the domain of readable values, independently enumerating exact points
 * in small grids and asking the real handler about every resulting draft.
 * @param {import("playwright").Page} js @param {import("playwright").Page} bare */
async function fallbackSweep(js, bare) {
  const field = js.getByLabel("Grid value", { exact: true });
  const url = (/** @type {string[]} */ parts) => base + "/number-grid/" + parts.join("/");
  for (const e of [-19, -22, -40]) {
    for (const sign of [-1n, 1n]) {
      const min = spell(sign, e, true);
      const at = url([min, "1", spell(1n, e + 1, true)]);
      await bare.goto(at);
      const [reply] = await Promise.all([
        bare.waitForResponse(r => r.request().method() === "POST" && r.url() === at),
        bare.getByRole("button", { name: "Submit" }).click(),
      ]);
      check("Untouched fallback prefill " + min, reply.status() === 200 && Number(await reply.text()) === Number(min));
    }
  }
  for (const whole of [-2n, -1n, 1n, 2n]) {
    for (const spacing of [1n, 3n]) {
      const origin = whole * 10n ** 17n;
      const points = Array.from({length: 81}, (_, i) => Number(spell(origin + BigInt(i) * spacing, -17)));
      const at = url([String(whole), spell(origin + 80n * spacing, -17), spell(spacing, -17)]);
      for (const [key, count] of /** @type {const} */ ([["ArrowUp", 1], ["ArrowDown", -1], ["PageUp", 10], ["PageDown", -10]])) {
        await js.goto(at);
        if (count < 0) await field.press("End");
        const ordered = count < 0 ? points.toReversed() : points;
        let expected = ordered[0];
        for (;;) {
          const next = ordered.findIndex(n => count > 0 ? n > expected : n < expected);
          if (next !== -1) expected = ordered[Math.min(next + Math.abs(count) - 1, ordered.length - 1)];
          await field.press(key);
          const sent = await field.inputValue();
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
    await field.press("End");
    await field.press("PageUp");
    const sent = await field.inputValue();
    const post = (/** @type {string} */ value) => js.request.post(at, {headers: {origin: base}, form: {value}});
    const reply = await post(sent);
    check("End stops at the exact-arithmetic budget for 1e" + e,
      reply.status() === 200 && Number(await reply.text()) === Number("1e" + (e + 20)) && (await post("1")).status() === 422, sent);
  }
  for (const s of ["1e-22", "3e-25"]) {
    const at = url(["1", "2", s]);
    await js.goto(at);
    await field.press("End");
    await field.press("ArrowUp");
    check("An origin outside the widget budget leaves manual entry for " + s,
      Number(await field.inputValue()) === 1 && await js.getByRole("button", {name: "Raise grid value"}).isDisabled() &&
      (await js.request.post(at, {headers: {origin: base}, form: {value: "2"}})).status() === 200);
  }
}
