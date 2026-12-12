// Differential against the ordinary-grid rule on main: native arrows, ten native
// steps per page, Home at min and End at the last grid point. Use the same engine
// for its native editing, event order and validity; never copy the widget's hints.
import { base, check } from "./helpers.mjs";

/** The binary64 next to `x` (`by` is 1n or -1n), in its shortest spelling. */
function adjacent(x, by) {
  const bits = new BigInt64Array(new Float64Array([x]).buffer);
  bits[0] += by;
  return String(new Float64Array(bits.buffer)[0]).replace("e+", "e");
}

/** A float hint as main's server draws it: the shortest digits in fixed notation. */
function fixed(text) {
  const [mantissa, power] = String(Number(text)).split(/e\+?/);
  if (!power) return mantissa;
  const sign = mantissa.startsWith("-") ? "-" : "", digits = mantissa.replace(/^-|\./g, ""), point = Number(power) + 1;
  return sign + (point > 0 ? digits.padEnd(point, "0") : "0." + "0".repeat(-point) + digits);
}

/** `n + 0.5` for a whole `n`, exactly. */
const half = n => (n < 0n ? "-" + (-n - 1n) : String(n)) + ".5";

/** A whole grid with drafts between its points: near 2^53 a binary64 reading rounds them. */
function whole(route, min, max, step) {
  const [lo, hi, stride] = [min, max, step].map(BigInt);
  const last = hi - (hi - lo) % stride;
  const drafts = new Set([half(lo), half(last - stride), half(last - 1n), half(last - 2n)]);
  if (last < hi) drafts.add(half(last));
  return [route, min, max, step, String(last), ...drafts];
}

// Fixed spellings for the native attributes, not BigInt(Number(step)): for
// example the decimal 1000000000000000100000 and its binary64 differ.
const coarsePairs = [
  ["1e21", "1e21"],
  ["1.0000000000000001e21", "1e21"],
  ["1.0000000000000001e21", "1.0000000000000001e21"],
  ["2e21", "1.0000000000000001e21"],
  ["1e38", "1e38"],
  ["5e25", "3.75e25"],
];

function* grids() {
  // Route, min, cap, step, last selectable point (fixed grid spelling), then drafts.
  const float = (...grid) => ["number-grid", ...grid];
  yield float("11", "999", "1", "999", "112");
  yield float("-19", "5", "3", "5", "-7");
  yield float("-1.20", "0.58", "0.01", "0.58", "-0.60");
  yield float("0.25", "0.9", "0.5", "0.75", "0.5");
  yield float("1", "10", "0.5", "10.0", "0.0000000000000000002e19");
  yield float("-1.25", "1.12", "0.25", "1.00", "-0.25");
  yield float("0.125", "0.5", "0.375", "0.500", "0.375");
  yield float("-5.75", "-1.5", "2.75", "-3.00", "-2.875");
  for (const exponent of [3, 12, 18, 21]) {
    const unit = "1" + "0".repeat(exponent);
    yield float("-" + unit, "2" + "0".repeat(exponent), unit, "2" + "0".repeat(exponent), "0");
  }
  for (const [cap, step] of coarsePairs) yield float("0", fixed(cap), fixed(step), fixed(step), "5e20");
  // The cap can truncate toward zero onto the next step. Compare even a
  // native POST refused by the handler; do not mistake it for a legal point.
  for (const by of [-1n, 0n, 1n]) {
    yield float("-0.01", adjacent(-0.001, by), "0.001", by > 0n ? "-0.002" : "-0.001", "-0.002", "-0.0000000000000000002e16");
  }
  const zeros = "0".repeat(1050);
  const long = ["2", "12"].flatMap(n => [n + "." + zeros, n + "." + zeros + "1"]);
  for (const route of ["number-grid", "integer-grid"]) yield [route, "-100", "100", "1", "100", ...long];
  // A cap's own digits don't refine a coarse grid: neighbors of aligned caps.
  for (const exponent of [15, 18, 21]) {
    const unit = 10n ** BigInt(exponent), x = Number(unit), [one, two] = [unit, 2n * unit].map(String);
    yield float("0", adjacent(x, 1n), one, one, String(unit / 2n));
    yield float("-" + one, adjacent(2 * x, 1n), one, two, "0", String(unit + unit / 2n));
    yield float("0", adjacent(2 * x, -1n), one, one, String(unit + unit / 2n));
  }
  // Even when the native engine misreads a draft, the grid hasn't lost a point.
  yield float("1e-18", "9e-17", fixed("2e-18"), fixed("8.9e-17"), "0.0000000000000000003e1", "3e-18");
  yield float("0", "1.5e-19", "1", "0", "1e-19");
  const top = String(2n ** 53n - 1n);
  yield whole("number-grid", "0", top, "1");
  yield whole("integer-grid", "0", top, "1");
  yield whole("integer-grid", "-" + top, top, "1");
  yield whole("integer-grid", "9007199254740000", top, "7");
  yield whole("integer-grid", "0", top, "1000");
}

// This control encodes main's handler, not the candidate's JS. For these known
// grids End's exact answer is fixture data, so no second decimal stepper is needed.
function reference([min, max, step, last, scripted = true]) {
  // Main's End compares the draft's exact decimal with its target, not a binary64 reading.
  const exact = text => {
    const m = /^(-?)(\d*)(?:\.(\d*))?(?:e([+-]?\d+))?$/i.exec(text);
    if (!m || !(m[2] || m[3])) return text;
    const fraction = m[3] ?? "", digits = (m[2] + fraction).replace(/^0+/, ""), trimmed = digits.replace(/0+$/, "");
    return trimmed ? m[1] + trimmed + "e" + (Number(m[4] ?? 0) - fraction.length + digits.length - trimmed.length) : "0";
  };
  // Main pads the stored prefill too. Even a trailing zero affects the
  // browser's comparison at blur and hence whether it sends a trusted change.
  const pad = value => {
    if (!value || !step.includes(".") || /e/i.test(value)) return value;
    const [whole, fraction = ""] = value.split(".");
    return whole + "." + fraction.padEnd(step.split(".")[1].length, "0");
  };
  const i = document.createElement("input");
  Object.assign(i, {type: "number", name: "value", required: true, min, max, step, defaultValue: pad(min)});
  document.querySelector("input[type=number]").replaceWith(i);
  if (!scripted) return;
  i.addEventListener("keydown", event => {
    const before = i.value;
    if (event.key === "PageUp") i.stepUp(10);
    else if (event.key === "PageDown") i.stepDown(10);
    else if (event.key === "Home") i.value = min;
    else if (event.key === "End") {
      const probe = i.cloneNode();
      probe.value = last;
      if (exact(before) !== exact(last) && probe.checkValidity()) i.value = last;
    } else return;
    if (event.key !== "End" && pad(i.value) !== i.value) i.value = pad(i.value);
    if (i.value !== before) {
      for (const type of ["input", "change"]) i.dispatchEvent(new Event(type, {bubbles: true}));
    }
    event.preventDefault();
  });
}

async function sample(page, url, hints, key, draft, caret, control) {
  await page.goto(url);
  if (control) await page.evaluate(reference, hints);
  const field = page.locator("input[type=number]");
  await field.fill(draft);
  if (caret) await field.press(caret);
  const trace = await field.evaluateHandle(i => {
    const events = [];
    window.addEventListener("keydown", e => events.push("cancelled:" + e.defaultPrevented), {once: true});
    for (const type of ["input", "change"]) i.addEventListener(type, e => events.push(type + ":" + e.isTrusted));
    return events;
  });
  await field.press(key);
  if (caret) await field.press("2");
  await field.blur();
  const events = await trace.jsonValue();
  await trace.dispose();
  const draftAfter = await field.inputValue();
  if (!await field.evaluate(i => i.form.checkValidity())) return [events, draftAfter, null, "blocked"];
  const [reply] = await Promise.all([
    page.waitForResponse(r => r.request().method() === "POST" && r.url() === url),
    page.waitForEvent("load"),
    field.evaluate(i => i.form.requestSubmit()),
  ]);
  return [events, draftAfter, new URLSearchParams(reply.request().postData()).get("value"), reply.status()];
}

export async function nativeGridSweep(browser) {
  const widget = await browser.newPage(), oracle = await browser.newPage();
  const bare = await browser.newPage({javaScriptEnabled: false});
  try {
    // These exact strides round to tenths at every index. Firefox cannot advance
    // past the first point with the longer hint. Compare to an independent native
    // input with the equivalent stride, then walk both ways without resetting it.
    for (const [min, max, count] of [[10, "10.45", 5], [1000, "1006.35", 64]]) {
      const url = base + "/number-grid/" + min + "/" + max + "/0.10000000000000002";
      for (const page of [widget, bare]) {
        await page.goto(url);
        const field = page.locator("input[type=number]");
        check(url + " keeps native validation", await field.getAttribute("step") === "0.1");
        for (const direction of [1, -1]) {
          for (let i = 1; i < count; i++) {
            const k = direction > 0 ? i : count - 1 - i;
            const expected = String((min * 10 + k) / 10);
            await field.press(direction > 0 ? "ArrowUp" : "ArrowDown");
            const sent = await field.inputValue();
            const reply = await page.request.post(url, {headers: {origin: base}, form: {value: sent}});
            check(url + " native " + direction + " reaches " + expected + (page === bare ? " without script" : ""),
              sent === expected && await field.evaluate(i => i.validity.valid) &&
              reply.status() === 200 && Number(await reply.text()) === Number(expected), sent);
          }
        }
      }
      const hints = [String(min), max, "0.1", String((min * 10 + count - 1) / 10)];
      for (const key of ["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"]) {
        const [expected, actual] = await Promise.all([oracle, widget].map((page, n) =>
          sample(page, url, hints, key, String(min + 0.2), "", n === 0)));
        check(url + " native " + key, JSON.stringify(actual) === JSON.stringify(expected), JSON.stringify(actual));
      }
    }
    for (const [cap, step] of coarsePairs) {
      const coarse = base + "/number-grid/0/" + cap + "/" + step;
      await bare.goto(coarse);
      await bare.locator("input[type=number]").press("ArrowUp");
      const [posted] = await Promise.all([
        bare.waitForResponse(r => r.request().method() === "POST" && r.url() === coarse),
        bare.getByRole("button", {name: "Submit"}).click(),
      ]);
      const sent = new URLSearchParams(posted.request().postData()).get("value");
      check("Coarse two-point grid to " + cap + " by " + step + " steps natively without script",
        sent === String(Number(step)) && posted.status() === 200,
        sent + ", HTTP " + posted.status());
    }
    let cases = 0;
    for (const grid of grids()) {
      const [route, min, max, step, last, ...drafts] = grid;
      const url = base + "/" + route + "/" + [min, max, step].join("/");
      // Main draws an integer field's maximum at its last point, a float's cap as itself.
      const hints = [fixed(min), route === "integer-grid" ? last : fixed(max), step, last];
      if (min === "-0.01") {
        for (const [key, draft] of [["ArrowUp", "-0.002"], ["PageUp", min]]) {
          const expected = await sample(bare, url, [...hints, false], key, draft, "", true);
          const actual = await sample(bare, url, hints, key, draft, "", false);
          check("Negative cap " + max + " " + key + " without script", JSON.stringify(actual) === JSON.stringify(expected),
            JSON.stringify(actual) + " expected " + JSON.stringify(expected));
        }
      }
      const starts = [[min, ""], [max, ""], ...drafts.map(draft => [draft, ""]), ["", ""], [min, "ArrowRight"], [last, "ArrowLeft"]];
      for (const key of ["Home", "End", "PageUp", "PageDown", "ArrowUp", "ArrowDown"]) {
        for (const [draft, caret] of starts) {
          const [expected, actual] = await Promise.all([oracle, widget].map((page, n) =>
            sample(page, url, hints, key, draft, caret, n === 0)));
          const a = JSON.stringify(actual), e = JSON.stringify(expected);
          cases++;
          const label = draft.length > 1000 ? draft.slice(0, 3) + "..." + draft.at(-1) + " (" + draft.length + " chars)" : draft;
          check(route + " " + [min, max, step].join("/") + " " + key + " from " + JSON.stringify(label) + " " + caret,
            a === e, a === e ? "" : a + " expected " + e);
        }
      }
    }
    check("Native-grid differential covers " + cases + " paired cases", cases > 0);
  } finally {
    await bare.close();
    await oracle.close();
    await widget.close();
  }
}
