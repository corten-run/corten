import { driverStep, base, check, reportChecksAfter, withPage } from "./helpers.mjs";

export async function handlerEncoding(page) {
  // `data-on` is single-quoted, so the JSON of a handler's arguments (here the feed's address and
  // the formats) goes in with its quotes as they are, and the watch above read them as written.
  {
    const served = await driverStep("handlerEncoding: served: text", (await driverStep("handlerEncoding: served: get", page.request.get(base), 30_000)).text());
    const watched = /data-on='connect:live_prices\.watch\(([^']*)\)'/.exec(served)?.[1] ?? "";
    check(
      "data-on is single-quoted, its JSON's quotes as they are",
      watched.includes('"/feed/stocks"') && watched.includes('%{"z":') && !served.includes('data-on="') && !/data-on='[^']*&quot;/.test(served),
      watched.slice(0, 120),
    );
  }
}

export async function opaqueHandlerScope(browser) {
  await reportChecksAfter((check) => withPage(browser, "shared handler scope", async (page) => {
    const parents = page.locator('[data-scope="shared-refs-page"]');
    const parent = parents.nth(1);
    const child = parent.locator('[data-scope="part-boundary"]');
    for (const kind of ["inline", "macro", "function", "closure", "opaque"]) {
      await page.goto(`${base}/smoke/shared-refs`);
      const button = child.getByRole("button", { name: `Check ${kind} handler scope` });
      const binding = await driverStep("opaqueHandlerScope: binding: getAttribute", button.getAttribute("data-on"), 30_000);
      check(`${kind} markup encodes its parent scope`, binding === "click:shared_ref_scope.run($c/shared-refs-page)", binding ?? "");
      await driverStep("opaqueHandlerScope: button: click", button.click(), 30_000);
      await driverStep("opaqueHandlerScope: page: waitFor", page.locator('[title="Shared handler ran"]').waitFor({ timeout: 5000 }), 30_000);
      check(`a shared handler in ${kind} markup acts on its parent, not the nested scope`,
        (await driverStep("opaqueHandlerScope: parent: getAttribute", parent.getAttribute("title"), 30_000)) === "Shared handler ran" &&
        (await driverStep("opaqueHandlerScope: child: getAttribute", child.getAttribute("title"), 30_000)) === null && (await driverStep("opaqueHandlerScope: parents: getAttribute", parents.nth(0).getAttribute("title"), 30_000)) === null);
    }
    await driverStep("opaqueHandlerScope: page: press", page.keyboard.press("Escape"), 30_000);
    check("a document key handler acts on its own root, not the surrounding component",
      (await driverStep("opaqueHandlerScope: child: count", child.locator('[data-scope="document-key"][title="Shared handler ran"]').count())) === 1 &&
      (await driverStep("opaqueHandlerScope: child: getAttribute", child.getAttribute("title"), 30_000)) === null);

    const activate = async (stage, label) => {
      const part = child.getByText(label, { exact: true });
      await driverStep("opaqueHandlerScope: activate: evaluate", parent.evaluate((el) => el.removeAttribute("title")), 30_000);
      await driverStep("opaqueHandlerScope: activate: click", part.click(), 30_000);
      await driverStep("opaqueHandlerScope: activate: waitFor", parent.and(page.locator('[title="Owner handler ran"]')).waitFor({ timeout: 5000 }), 30_000);
      check(`the part activates its owner after ${stage}`,
        (await driverStep("opaqueHandlerScope: activate: getAttribute", part.getAttribute("data-on"), 30_000)) === "click:shared_refs_page.mark($c/shared-refs-page)" &&
        (await driverStep("opaqueHandlerScope: activate: getAttribute", child.getAttribute("title"), 30_000)) === null && (await driverStep("opaqueHandlerScope: activate: getAttribute", parents.first().getAttribute("title"), 30_000)) === null);
    };
    await driverStep("opaqueHandlerScope: child: click", child.getByRole("button", { name: "Check detached save" }).click(), 30_000);
    await driverStep("opaqueHandlerScope: parent: waitFor", parent.and(page.locator('[title="Save handler ran"]')).waitFor({ timeout: 5000 }), 30_000);
    check("a detached ref and scope both target the owner despite a child ref with the same name",
      await driverStep("opaqueHandlerScope: child: isEnabled", child.getByRole("button", { name: "Owner save" }).isEnabled(), 30_000) &&
      await driverStep("opaqueHandlerScope: child: isDisabled", child.getByRole("button", { name: "Child save" }).isDisabled(), 30_000));
    await activate("initial load", "Original 2");
    const shell = await driverStep("opaqueHandlerScope: shell: elementHandle", page.locator("html").elementHandle(), 30_000);
    const retained = await page.evaluate(() => "navigation" in window);
    await driverStep("opaqueHandlerScope: page: click", page.getByRole("link", { name: "Navigate with part" }).click(), 30_000);
    await driverStep("opaqueHandlerScope: parents: waitFor", parents.first().getByText("Replacement 1", { exact: true }).waitFor(), 30_000);
    if (retained) check("the part was navigated to in the same shell", await driverStep("opaqueHandlerScope: shell: evaluate", shell.evaluate((el) => el.isConnected), 30_000));
    await activate("navigation", "Original 2");
    await driverStep("opaqueHandlerScope: parent: click", parent.getByRole("button", { name: "Replace part" }).click(), 30_000);
    await activate("patch_or", "Replacement 2");
  }));
}

export async function handlerArguments(browser) {
  // A handler is given its text and JSON arguments as the server had them, with an apostrophe
  // (`&#39;` in the single-quoted attribute), quotes, `&` and `<` in them, and so are the text and
  // the booleans elements give their refs (`ref={said.with(..)}`, `data-ref-value`, JSON read with
  // `JSON.parse`), in the page's order.
  await reportChecksAfter((check) => withPage(browser, "Quoted arguments", async (quoted) => {
    await quoted.goto(`${base}/smoke/quoted`);
    const got = await quoted
      .waitForFunction(() => document.getElementById("quoted")?.textContent || null, undefined, { timeout: 5000 })
      .then((shown) => driverStep("handlerArguments: got: jsonValue", shown.jsonValue()), () => null);
    const served = await driverStep("handlerArguments: served: text", (await driverStep("handlerArguments: served: get", quoted.request.get(`${base}/smoke/quoted`), 30_000)).text());
    const text = `It's "<b>" & more`;
    const written = `It&#39;s \\"&lt;b&gt;\\" &amp; more`;
    check(
      "a handler gets text and JSON arguments with an apostrophe, quotes, & and < in them as the server had them",
      got !== null &&
        JSON.stringify(JSON.parse(got).slice(0, 2)) === JSON.stringify([text, [text]]) &&
        served.includes(`data-on='connect:quoted.show($t,"${written}",["${written}"],=said,=held)'`),
      `${got} ${/data-on='[^']*'/.exec(served)?.[0] ?? "no data-on"}`,
    );
    check(
      "a handler gets the text and the booleans elements give their refs, an apostrophe, quotes, &, < and > in the text, as the server had them",
      got !== null &&
        JSON.stringify(JSON.parse(got).slice(2)) === JSON.stringify([[text, "plain"], [true, false]]) &&
        served.includes(`<li data-ref="said" data-ref-value='"${written}"'>`) &&
        served.includes(`<li data-ref="held" data-ref-value='true'>`),
      `${got} ${/<li data-ref="said"[^>]*>/.exec(served)?.[0] ?? "no ref value"}`,
    );
  }));

  // Two elements with one data-on text and a JSON array argument, [0]: the handler adds to the
  // array it gets. The first is pressed twice, then the second once; sharing the array would
  // show the first's two additions in the second.
  await reportChecksAfter((check) => withPage(browser, "Pushed arguments", async (page) => {
    await page.goto(`${base}/smoke/pushed`);
    const first = page.locator('[data-push="first"]');
    const second = page.locator('[data-push="second"]');
    const sameText = (await driverStep("handlerArguments: sameText: getAttribute", first.getAttribute("data-on"), 30_000)) === (await driverStep("handlerArguments: sameText: getAttribute", second.getAttribute("data-on"), 30_000));
    for (const button of [first, first, second]) {
      // A click before the module is in runs nothing, so press until the text changes, once.
      const before = await driverStep("handlerArguments: before: textContent", button.textContent(), 30_000);
      for (let tries = 0; tries < 20 && (await driverStep("handlerArguments: button: textContent", button.textContent(), 30_000)) === before; tries += 1) {
        await driverStep("handlerArguments: button: click", button.click(), 30_000);
        await page.waitForFunction(({ el, before }) => el?.textContent !== before, { el: await driverStep("handlerArguments: button: elementHandle", button.elementHandle(), 30_000), before }, { timeout: 250 }).catch(() => {});
      }
    }
    const pushed = `${await driverStep("handlerArguments: pushed: textContent", first.textContent(), 30_000)} ${await driverStep("handlerArguments: pushed: textContent", second.textContent(), 30_000)}`;
    check("two elements with the same data-on text and a JSON array argument each get their own array", sameText && pushed === "[0,1,2] [0,1]", `${pushed} (same text: ${sameText})`);
  }));

  await reportChecksAfter((check) => withPage(browser, "nested handler scope", async (scoped) => {
    await scoped.goto(`${base}/smoke/scope`);
    const probes = scoped.locator("[data-scope-probe]");
    const names = await driverStep("handlerArguments: names: evaluateAll", probes.evaluateAll((items) => items.map((p) => p.getAttribute("data-scope-probe")).join(",")));
    check("the nested scope fixture has both inside and outside controls", names === "inside,section,outside,other", names);
    for (const [root, expected] of [
      ["hoisted", "inside,section"],
      ["subject", "inside,section"],
      ["ancestor", "section"],
      ["filtered", "inside,section"],
    ]) {
      const matched = await driverStep("handlerArguments: matched: evaluateAll", probes.evaluateAll(
        (probes, root) => probes.filter((p) => getComputedStyle(p).getPropertyValue(`--smoke-${root}-scope`) === "yes").map((p) => p.getAttribute("data-scope-probe")).join(","),
        root,
      ));
      check(`the ${root} inner scope styles only its owned paragraphs`, matched === expected, matched);
    }
  }));
  // A handler given a form's fields (`js::fill(f.weight, ..)`) gets their controls when it runs,
  // found by name in its own form: a select, an input, a textarea, a checkbox, a radio group's
  // inputs and a row's field (`parcels[1].weight`), which a component with no refs draws. A call
  // whose form has no such control, or one of another kind, runs nothing and says which.
  await reportChecksAfter((check) => withPage(browser, "handler form controls", async (shipped) => {
    /** @type {string[]} */
    const shipErrors = [];
    shipped.on("pageerror", (e) => shipErrors.push(e.message));
    await shipped.goto(`${base}/smoke/fields`);
    const served = await driverStep("handlerArguments: served: text", (await driverStep("handlerArguments: served: get", shipped.request.get(`${base}/smoke/fields`), 30_000)).text());
    await shipped.selectOption('select[name="service"]', "air");
    const filled = await shipped
      .waitForFunction(() => document.querySelector("#ship-form output")?.textContent || null, undefined, { timeout: 5000 })
      .then(
        () =>
          shipped.evaluate(() => {
            const form = /** @type {HTMLFormElement} */ (document.getElementById("ship-form"));
            /** @param {string} name */
            const at = (name) => /** @type {HTMLInputElement} */ (form.querySelector(`[name="${name}"]`));
            const size = /** @type {HTMLInputElement | null} */ (form.querySelector('[name="size"]:checked'));
            return [form.querySelector("output")?.textContent, at("weight").value, at("note").value, at("gift").checked, size?.value, at("parcels[1].weight").value].join("|");
          }),
        () => null,
      );
    check(
      "a page whose handlers take a form field loads the field module",
      await shipped.evaluate(() => performance.getEntriesByType("resource").some((e) => /\/corten-field\.js(\?|$)/.test(e.name))),
    );
    check(
      "a handler gets a form's fields as their controls, each of the kind it takes, from the form it is in",
      filled === "select,input,textarea,input,input,small,large|2|by air|true|small|2" &&
        served.includes(`data-on='change:ship_form.fill(~s"service",~i"weight",~t"note",~i"gift",~*"size",~i"parcels[1].weight",@out)'`),
      `${filled} ${/data-on='change:[^']*'/.exec(served)?.[0] ?? "no data-on"}`,
    );
    for (const [name, field, has] of [["Weigh the note", "note", "its form has textarea"], ["Weigh elsewhere", "weight", "its form has none"]]) {
      const before = shipErrors.length;
      await driverStep("handlerArguments: shipped: click", shipped.getByRole("button", { name }).click(), 30_000);
      for (let waited = 0; shipErrors.length === before && waited < 5000; waited += 50) await shipped.waitForTimeout(50);
      // Long enough for a second report, which would be a fault.
      await shipped.waitForTimeout(100);
      const said = shipErrors.slice(before);
      check(
        `a call given a form field its form does not have as the handler takes it runs nothing and says why (${name.toLowerCase()})`,
        said.length === 1 && said[0].includes(`corten: ship_form.weigh takes field ${field} as one <input>, and ${has}`) && (await shipped.inputValue('#ship-form [name="weight"]')) === "2",
        said.join(" | "),
      );
    }
    // A button whose `form=` names no form belongs to none, as a submit has it, though a form is
    // around it: its field is not that form's, whose gift box would otherwise be given. (Its own
    // field, so its message differs from the last: WebKit folds a repeated one.)
    {
      const before = shipErrors.length;
      await shipped.evaluate(() => {
        // Built from elements, not markup: the page requires Trusted Types.
        const orphan = Object.assign(document.createElement("button"), { type: "button", id: "orphan", textContent: "Orphan" });
        orphan.setAttribute("form", "missing");
        orphan.setAttribute("data-on", 'click:ship_form.weigh(~i"gift")');
        document.getElementById("ship-form")?.append(orphan);
      });
      await shipped.click("#orphan");
      for (let waited = 0; shipErrors.length === before && waited < 5000; waited += 50) await shipped.waitForTimeout(50);
      await shipped.waitForTimeout(100);
      const said = shipErrors.slice(before);
      check(
        "a call from a control whose form= names no form is given none of the form around it",
        said.length === 1 && said[0].includes("corten: ship_form.weigh takes field gift as one <input>, and it is in no form") && (await shipped.inputValue('#ship-form [name="gift"]')) === "on",
        said.join(" | "),
      );
    }
    // The form a field is found in: the form itself for an `on:` on it, the one around a list (a
    // deck's lines), the one a button outside joins with `form=`, and the one around a label, not
    // the form of the control it labels, which `form=` joins to the first.
    {
      await shipped.dispatchEvent("#ship-form", "dblclick");
      await shipped.click("#ship-form ul li");
      await driverStep("handlerArguments: shipped: click", shipped.getByRole("button", { name: "Mark from outside" }).click(), 30_000);
      await driverStep("handlerArguments: shipped: click", shipped.getByText("Mark from the label").click(), 30_000);
      const marks = await shipped
        .waitForFunction(() => document.querySelectorAll("[data-form]").length === 4, undefined, { timeout: 5000 })
        .then(
          () => true,
          () => false,
        )
        .then(() =>
          shipped.evaluate(() =>
            ["#ship-form", "#ship-form ul", 'button[form="ship-form"]', "#label-form label"].map((at) => document.querySelector(at)?.getAttribute("data-form") ?? "none").join(","),
          ),
        );
      check(
        "a field is found in the form an on: is on, the one around a list, the one a control outside joins with form=, and the one around a label, not its control's",
        marks === "ship-form,ship-form,ship-form,label-form",
        marks,
      );
    }    // A form-associated custom element is a listed element too: its form= names its form, as a
    // control's does, so a field is found in that form, not in the one around it, nor in none
    // when no form is around it.
    {
      const faced = await shipped.evaluate(async () => {
        customElements.define(
          "smoke-control",
          class extends HTMLElement {
            static formAssociated = true;
          },
        );
        // Built from elements, not markup: the page requires Trusted Types.
        const other = Object.assign(document.createElement("form"), { id: "face-form" });
        other.append(Object.assign(document.createElement("input"), { name: "weight" }));
        document.body.append(other);
        const on = document.querySelector("#ship-form ul")?.getAttribute("data-on") ?? "";
        const controls = [document.createElement("smoke-control"), document.createElement("smoke-control")];
        for (const control of controls) {
          control.setAttribute("form", "face-form");
          control.setAttribute("data-on", on);
          control.textContent = "Mark";
        }
        document.getElementById("ship-form")?.append(controls[0]);
        document.body.append(controls[1]);
        for (const control of controls) control.click();
        for (let waited = 0; controls.some((c) => !c.hasAttribute("data-form")) && waited < 5000; waited += 50) await new Promise((done) => setTimeout(done, 50));
        return `${on.startsWith("click:") ? "" : `${on} `}${controls.map((c) => c.getAttribute("data-form") ?? "none").join(",")}`;
      });
      check("a field is found in the form a form-associated custom element's form= names, in a form or out of one", faced === "face-form,face-form", faced);
    }
    // A group no control of the form has is empty; one whose name is the form's select runs
    // nothing and says why.
    {
      await driverStep("handlerArguments: shipped: click", shipped.getByRole("button", { name: "Count extras" }).click(), 30_000);
      const before = shipErrors.length;
      await driverStep("handlerArguments: shipped: click", shipped.getByRole("button", { name: "Count services" }).click(), 30_000);
      for (let waited = 0; shipErrors.length === before && waited < 5000; waited += 50) await shipped.waitForTimeout(50);
      await shipped.waitForTimeout(100);
      const said = shipErrors.slice(before);
      const counts = await shipped.evaluate(() =>
        ["Count extras", "Count services"].map((name) => [...document.querySelectorAll("button")].find((b) => b.textContent === name)?.getAttribute("data-count") ?? "none").join(","),
      );
      check("a handler given a group no control of its form has gets []", counts.startsWith("0,"), counts);
      check(
        "a call given a group whose name is its form's select runs nothing and says why",
        counts.endsWith(",none") && said.length === 1 && said[0].includes("corten: ship_form.count takes field service as every <input>, and its form has select"),
        `${counts} ${said.join(" | ")}`,
      );
    }
    // The control is found each time the handler runs: one a patch replaced is the new one, and
    // the old one, gone from the page, is not touched. It is found by its name, not its id: an
    // element of the form whose id is the field's name (which the form's index of names also
    // holds) is not a second control of it.
    const replaced = await shipped.evaluate(async () => {
      const old = /** @type {HTMLInputElement} */ (document.querySelector('#ship-form [name="weight"]'));
      const fresh = Object.assign(document.createElement("input"), { name: "weight", value: "1" });
      old.replaceWith(fresh);
      fresh.after(Object.assign(document.createElement("output"), { id: "weight" }));
      const select = /** @type {HTMLSelectElement} */ (document.querySelector('#ship-form [name="service"]'));
      select.value = "ground";
      select.dispatchEvent(new Event("change", { bubbles: true }));
      await new Promise((done) => setTimeout(done, 100));
      return `${fresh.value},${old.value}`;
    });
    check("a handler given a field gets the control its form has when it runs, not one a patch replaced, nor an element whose id is its name", replaced === "9,2", replaced);
  }));
}
