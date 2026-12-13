// Differential against the ordinary-grid rule on main: native arrows, ten native
// steps per page, Home at min and End at the last grid point. Use the same engine
// for its native editing, event order and validity; never copy the widget's hints.
import { decimal, spell, equal, submit } from "./number-grid.mjs";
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
  // The cap can truncate toward zero onto the next step.
  for (const by of [-1n, 0n, 1n]) {
    const last = by > 0n ? "-0.002" : "-0.001";
    yield float("-0.01", adjacent(-0.001, by), "0.001", last, "-0.003", "-0.002", "-0.0000000000000000002e16");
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

async function sample(page, draft, key, caret = "") {
  const input = page.locator("input[type=number]");
  await input.fill(draft);
  if (caret) await input.press(caret);
  return observe(input, key);
}

async function observe(input, key) {
  const trace = await input.evaluateHandle(i => {
    const events = [];
    const log = e => events.push(e.type);
    for (const type of ["input", "change"]) i.addEventListener(type, log);
    return () => {
      for (const type of ["input", "change"]) i.removeEventListener(type, log);
      return [i.value, events.join(), i.validity.valid];
    };
  });
  await input.press(key);
  const result = await trace.evaluate(read => read());
  await trace.dispose();
  return result;
}

// Independently scale the entire draft, including all its fractional digits.
// Main's native result is the control only where it actually selected this
// decimal. In particular don't bless a backward step or a rejected cap.
function expected(grid, draft, key) {
  const [route, min, , step, last] = grid;
  const parts = [min, step, last, draft || "0"].map(decimal);
  const e = Math.min(...parts.map(p => p.exponent));
  const [lo, stride, hi, from] = parts.map(p => p.digits * 10n ** BigInt(p.exponent - e));
  const same = n => n === from || (route === "number-grid" && Number(spell(n, e)) === Number(draft));
  const up = key.endsWith("Up");
  let result = key === "Home" ? lo : hi;
  if (key !== "Home" && key !== "End") {
    if (draft && (up ? from >= hi : from <= lo)) return draft;
    // Start at the nearer endpoint in the requested direction, and
    // count whole steps back towards the draft.
    const direction = up ? stride : -stride;
    const end = up ? hi : lo;
    result = end - ((end - from - (up ? 1n : -1n)) / direction) * direction;
    if (draft && same(result)) result += direction;
    if (key.startsWith("Page")) result += 9n * direction;
    result = result < lo ? lo : result > hi ? hi : result;
  }
  return draft && same(result) ? draft : spell(result, e);
}

// The upper rounding boundary of -0.002 is included (even significand).
// Scale by the binary spacing first, then spell the half-unit as an exact
// decimal. Averaging the two floats would round back to the endpoint.
async function negativeSpellings(bare, widget, url, last, next, drawn) {
  const point = Number(last);
  const unit = Number(adjacent(point, -1n)) - point;
  const places = 1 - Math.log2(unit);
  const boundary = (2n * BigInt(point / unit) + 1n) * 5n ** BigInt(places);
  const scaled = text => {
    const {digits, exponent} = decimal(text);
    return digits * 10n ** BigInt(exponent + places);
  };
  check("The widest native hint is strictly above the last step's rounding interval",
    scaled(drawn) > boundary && scaled(drawn) + 10n ** BigInt(places - 18) === scaled(next), drawn);
  for (const page of [bare, widget]) {
    for (const text of ["-0.0019999999999999999", spell(boundary, -places)]) {
      await page.goto(url);
      const input = page.locator("input[type=number]");
      await input.fill(text);
      const label = (page === bare ? "Without" : "With") + " script, submit the spelling " + text;
      await submit(page, url, input, label, text, last);
    }
  }
  for (const value of [spell(boundary + 1n, -places), "-0.0015", drawn]) {
    const reply = await bare.request.post(url, {headers: {origin: base}, form: {value}});
    check("The handler rejects the off-grid spelling " + value, reply.status() === 422);
  }

  // One native unit apart, there is no intervening fixed hint. Rounding
  // max down to the last step would block this alias on Chromium and WebKit.
  const tight = base + "/number-grid/-0.001000000000000004/-0.0010000000000000002/1e-18";
  const alias = "-0.0010000000000000009999";
  for (const page of [bare, widget]) {
    await page.goto(tight);
    const input = page.locator("input[type=number]");
    await input.fill(alias);
    const label = (page === bare ? "Without" : "With") + " script, keep an alias when no native hint separates steps";
    await submit(page, tight, input, label, alias, "-0.001000000000000001");
  }
}

async function negativeCap(bare, oracle, widget, url, [min, max, step, last]) {
  const below = last === "-0.002";
  const prior = below ? "-0.003" : "-0.002";
  const next = below ? "-0.001" : "0";
  await Promise.all([bare.goto(url), oracle.goto(url)]);
  const field = bare.locator("input[type=number]");
  const drawn = await field.getAttribute("max");
  if (!below) check("Native maximum at " + max, drawn === max, drawn);
  // Script-disabled pages cannot run event listeners. Observe the same native
  // hints on an unenhanced input too, where listeners can record a false event.
  await oracle.evaluate(reference, [min, drawn, step, last, false]);
  await field.fill(prior);
  await field.press("ArrowUp");
  const [reached, changes] = await sample(oracle, prior, "ArrowUp");
  check("Native arrow reaches " + last + " at " + max,
    await field.inputValue() === last && reached === last && changes.includes("input"), JSON.stringify({reached, changes}));
  // Do not fill again: the arrow can commit that edit, even when it cannot step.
  for (const key of ["ArrowUp", "PageUp"]) {
    await field.press(key);
    const [value, events, valid] = await observe(oracle.locator("input[type=number]"), key);
    check("Native " + key + " stops silently at " + last + " for " + max,
      await field.inputValue() === last && value === last && !events && valid, JSON.stringify({value, events, valid}));
  }
  const [posted] = await Promise.all([
    bare.waitForResponse(r => r.request().method() === "POST" && r.url() === url),
    bare.getByRole("button", {name: "Submit"}).click(),
  ]);
  const sent = new URLSearchParams(posted.request().postData()).get("value");
  const refused = await bare.request.post(url, {headers: {origin: base}, form: {value: next}});
  check("Without script, submit " + last + " but refuse " + next + " at " + max,
    sent === last && posted.status() === 200 && refused.status() === 422,
    sent + ", HTTP " + posted.status() + "/" + refused.status());
  if (below) await negativeSpellings(bare, widget, url, last, next, drawn);
}

export async function nativeGridSweep(browser) {
  const widget = await browser.newPage(), oracle = await browser.newPage();
  const bare = await browser.newPage({javaScriptEnabled: false});
  try {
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
    let pairs = 0, agreed = 0;
    const ordinary = new Set();
    for (const grid of grids()) {
      const [route, min, max, step, last, ...drafts] = grid;
      const url = base + "/" + route + "/" + [min, max, step].join("/");
      const hints = [fixed(min), route === "integer-grid" ? last : fixed(max), step, last];
      if (min === "-0.01") await negativeCap(bare, oracle, widget, url, hints);
      const starts = [min, max, ...drafts, ""].map(s => [s, ""]);
      starts.push([min, "ArrowRight"], [last, "ArrowLeft"]);
      await Promise.all([oracle.goto(url), widget.goto(url)]);
      await oracle.evaluate(reference, hints);
      for (const key of ["Home", "End", "PageUp", "PageDown", "ArrowUp", "ArrowDown"]) {
        for (const [draft, caret] of starts) {
          const [main, actual] = await Promise.all([oracle, widget].map(page => sample(page, draft, key, caret)));
          const target = expected(grid, draft, key);
          const [sent, events, valid] = actual;
          const moved = target !== draft;
          const post = await widget.request.post(url, {headers: {origin: base}, form: {value: sent}});
          const matches = equal(main[0], target) && main[1] === (moved ? "input,change" : "") && main[2];
          if (matches) {
            agreed++;
            if (min === "11" || min === "-19" || min === "-1.20" || min === "0.25") ordinary.add(key);
          }
          pairs++;
          const ok = (moved ? equal(sent, target) && valid && post.status() === 200 : sent === draft) &&
            events === (moved ? "input,change" : "") && (!matches || (equal(sent, main[0]) && main[1] === events && main[2] === valid));
          check(grid.slice(0, 4).join("/") + " " + key + " from " + JSON.stringify(draft.slice(0, 40)) + " " + caret,
            ok, ok ? "" : JSON.stringify({main, actual, target, status: post.status()}).slice(0, 400));
        }
      }
    }
    check("Main's ordinary values and event sequences agree on " + agreed + " of " + pairs + " decimal controls", ordinary.size === 6);
    for (const key of ["Home", "End"]) {
      const url = base + "/number-grid/11/999/1";
      await Promise.all([oracle.goto(url), widget.goto(url)]);
      await oracle.evaluate(reference, ["11", "999", "1", "999"]);
      for (const page of [oracle, widget]) {
        const field = page.locator("input[type=number]");
        await field.fill(key === "Home" ? "11" : "999");
        if (key === "End") await field.press("ArrowLeft");
        await field.press(key);
        await field.press("2");
      }
      const text = await widget.locator("input[type=number]").inputValue();
      check(key + " at the endpoint consumes the key without moving the caret",
        text === await oracle.locator("input[type=number]").inputValue() && text === (key === "Home" ? "112" : "9929"), text);
    }
  } finally {
    await bare.close();
    await oracle.close();
    await widget.close();
  }
}
