// Differential against the ordinary-grid rule on main: native arrows, ten native
// steps per page, Home at min and End at the last grid point. Use the same engine
// for its native editing, event order and validity; never copy the widget's hints.
import { base, check } from "./helpers.mjs";

function* grids() {
  // min, cap, step, last selectable point (fixed grid spelling), interior draft.
  yield ["11", "999", "1", "999", "112"];
  yield ["-19", "5", "3", "5", "-7"];
  yield ["-1.20", "0.58", "0.01", "0.58", "-0.60"];
  yield ["0.25", "0.9", "0.5", "0.75", "0.5"];
  yield ["-1.25", "1.12", "0.25", "1.00", "-0.25"];
  for (const exponent of [3, 12, 18, 21]) {
    const unit = "1" + "0".repeat(exponent);
    yield ["-" + unit, "2" + "0".repeat(exponent), unit, "2" + "0".repeat(exponent), "0"];
  }
  yield ["0", "1" + "0".repeat(21), "1" + "0".repeat(21), "1" + "0".repeat(21), "5e20"];
}

// This control encodes main's handler, not the candidate's JS. For these known
// grids End's exact answer is fixture data, so no second decimal stepper is needed.
function reference([min, max, step, last]) {
  const i = document.createElement("input");
  Object.assign(i, {type: "number", name: "value", required: true, min, max, step, defaultValue: min});
  document.querySelector("input[type=number]").replaceWith(i);
  i.addEventListener("keydown", event => {
    const before = i.value;
    if (event.key === "PageUp") i.stepUp(10);
    else if (event.key === "PageDown") i.stepDown(10);
    else if (event.key === "Home") i.value = min;
    else if (event.key === "End") {
      if (!before || Number(before) !== Number(last)) i.value = last;
    } else return;
    if (event.key !== "End" && i.value && step.includes(".") && !/e/i.test(i.value)) {
      const [whole, fraction = ""] = i.value.split(".");
      i.value = whole + "." + fraction.padEnd(step.split(".")[1].length, "0");
    }
    if (i.value !== before) {
      for (const type of ["input", "change"]) i.dispatchEvent(new Event(type, {bubbles: true}));
    }
    event.preventDefault();
  });
}

async function sample(page, url, grid, key, draft, caret, control) {
  await page.goto(url);
  if (control) await page.evaluate(reference, grid);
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
    const coarse = base + "/number-grid/0/1e21/1e21";
    await bare.goto(coarse);
    await bare.locator("input[type=number]").press("ArrowUp");
    const [posted] = await Promise.all([
      bare.waitForResponse(r => r.request().method() === "POST" && r.url() === coarse),
      bare.getByRole("button", {name: "Submit"}).click(),
    ]);
    const sent = new URLSearchParams(posted.request().postData()).get("value");
    check("Coarse two-point grid steps natively without script", sent === "1e+21" && posted.status() === 200,
      sent + ", HTTP " + posted.status());
    for (const grid of grids()) {
      const [min, max, step, last, interior] = grid;
      const url = base + "/number-grid/" + [min, max, step].join("/");
      for (const key of ["Home", "End", "PageUp", "PageDown", "ArrowUp", "ArrowDown"]) {
        for (const [draft, caret] of [[min, ""], [max, ""], [interior, ""], ["", ""], [min, "ArrowRight"], [last, "ArrowLeft"]]) {
          const [expected, actual] = await Promise.all([oracle, widget].map((page, n) =>
            sample(page, url, grid, key, draft, caret, n === 0)));
          const a = JSON.stringify(actual), e = JSON.stringify(expected);
          check(grid.slice(0, 3).join("/") + " " + key + " from " + JSON.stringify(draft) + " " + caret,
            a === e, a === e ? "" : a + " expected " + e);
        }
      }
    }
  } finally {
    await bare.close();
    await oracle.close();
    await widget.close();
  }
}
