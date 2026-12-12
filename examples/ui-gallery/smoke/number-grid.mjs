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
  yield ["0", "1e-8", "2.91e-17"];
  yield ["0", "2.0000000000000005e-18", "1.0000000000000003e-18"];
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
      for (const value of new Set([spell(last, e), spell(last, e, true), String(Number(spell(last, e, true)))])) {
        await bare.goto(url);
        await bare.getByLabel("Grid value", { exact: true }).fill(value);
        await submit(bare, "without script " + value, value, value);
      }
      for (const [kind, value] of [["off grid", lo + stride / 2n], ["above cap", hi + stride], ["below min", lo - stride]]) {
        const text = spell(BigInt(value), e, true);
        const response = await bare.request.post(url, { headers: { origin: base }, form: { value: text } });
        check(name + " typed POST refuses " + kind, response.status() === 422, `${text}, HTTP ${response.status()}`);
      }
    }
  } finally {
    await js.close();
    await bare.close();
  }
}
