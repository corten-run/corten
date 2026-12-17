import { base, skip, check, driverStep, reportChecksAfter, watchRoute, withCleanup, withPage } from "./helpers.mjs";

/**
 * @param {import("@playwright/test").Page} page
 * @param {string} name
 * @param {(collect: (what: string) => Promise<void>) => Promise<void>} run
 */
async function withHeapCollection(page, name, run) {
  const cdp = await driverStep(`${name}: open CDP session`, page.context().newCDPSession(page));
  await withCleanup(() => run(async (what) => {
    for (let pass = 1; pass <= 2; pass++) {
      await driverStep(`${name}: collect garbage ${pass}/2 (${what})`, cdp.send("HeapProfiler.collectGarbage"));
    }
  }), () => driverStep(`${name}: detach CDP session`, cdp.detach()));
}

/** @param {import("@playwright/test").Browser} browser */
async function detachedScreens(browser) {
  const name = "dirty detached screens are collectible without leaving the document";
  if (browser.browserType().name() !== "chromium") return skip(name, "requires Chromium's garbage collection probe");
  await withPage(browser, name, async (page) => {
    await driverStep("detached screens: open Alerts", page.goto(`${base}/alerts`));
    const counts = [];
    await withHeapCollection(page, "detached screens", async (collect) => {
      for (let i = 0; i < 5; i++) {
        const cycle = `detached screens: cycle ${i + 1}`;
        await driverStep(`${cycle}: remove screens`, page.evaluate(() => {
          const w = /** @type {Window & { screenProbes?: WeakRef<Element>[][], heldScreens?: Element[] }} */ (window);
          const probes = w.screenProbes ??= [[], [], []];
          const main = /** @type {HTMLElement} */ (document.querySelector("main"));
          for (const [kind, group] of probes.entries()) {
            const screen = document.createElement("section");
            const field = document.createElement("input");
            screen.append(field);
            main.append(screen);
            field.value = "edited";
            if (kind !== 1) field.dispatchEvent(new Event("input", { bubbles: true }));
            if (kind === 2) (w.heldScreens ??= []).push(screen);
            group.push(new WeakRef(screen));
            screen.remove();
          }
        }));
        // Exercise direct field removal and adoption separately from removal of a whole screen.
        await driverStep(`${cycle}: remove and adopt individual fields`, page.evaluate(() => {
          const w = /** @type {Window & { leafProbes?: WeakRef<Element>[] }} */ (window);
          const probes = w.leafProbes ??= [];
          const main = /** @type {HTMLElement} */ (document.querySelector("main"));
          const elsewhere = document.implementation.createHTMLDocument();
          for (const adopt of [false, true]) {
            const field = document.createElement("input");
            main.append(field);
            field.value = "edited";
            field.dispatchEvent(new Event("input", { bubbles: true }));
            probes.push(new WeakRef(field));
            if (adopt) {
              elsewhere.body.append(field);
              if (!field.isConnected || field.ownerDocument === document) throw Error("field was not adopted into a connected document");
            } else field.remove();
          }
        }));
        await collect(`cycle ${i + 1}`);
        counts.push(await driverStep(`${cycle}: read weak probes`, page.evaluate(() => {
          const w = /** @type {Window & { screenProbes?: WeakRef<Element>[][], leafProbes?: WeakRef<Element>[] }} */ (window);
          return { screens: w.screenProbes?.map((group) => group.filter((ref) => ref.deref()).length),
            leaves: w.leafProbes?.filter((ref) => ref.deref()).length };
        })));
      }
    });
    check(name, counts.every(({ screens, leaves }, i) => screens?.[0] === 0 && screens[1] === 0 && screens[2] === i + 1 && leaves === 0),
      JSON.stringify({ screenOrder: "dirty,untyped,held", counts }));
  });
}

/** @param {import("@playwright/test").Browser} browser @param {boolean} [withoutWeakRef] */
async function reinsertedField(browser, withoutWeakRef = false) {
  const name = "back and forward preserve both a still-live dirty field and one detached and returned between tasks" +
    (withoutWeakRef ? " without WeakRef" : "");
  await withPage(browser, name, async (page) => {
    if (withoutWeakRef) await driverStep("reinserted field: hide WeakRef before runtime startup", page.addInitScript(() => {
      Reflect.deleteProperty(globalThis, "WeakRef");
      if (typeof WeakRef !== "undefined") throw Error("WeakRef is still available");
    }));
    await driverStep("reinserted field: open News", page.goto(`${base}/news`));
    await driverStep("reinserted field: mark original document", page.evaluate(() => {
      /** @type {Window & { originalDocument?: Document }} */ (window).originalDocument = document;
    }));
    await driverStep("reinserted field: open Alerts", page.click('header nav a[href="/alerts"]'));
    await driverStep("reinserted field: select a stock", page.selectOption("#alert-form select", "SOLR"));
    await driverStep("reinserted field: fill the price", page.fill("#alert-form input[name=above]", "234.56"));
    await driverStep("reinserted field: move the select and remove the price subtree", page.evaluate(() => {
      const w = /** @type {Window & { detachedField?: Element }} */ (window);
      const form = /** @type {Element} */ (document.querySelector("#alert-form"));
      const select = /** @type {Element} */ (form.querySelector("select"));
      select.remove();
      form.prepend(select);
      const field = /** @type {Element} */ (document.querySelector('#alert-form input[name="above"]'));
      const wrapper = document.createElement("div");
      field.before(wrapper);
      wrapper.append(field);
      w.detachedField = wrapper;
      wrapper.remove();
    }));
    // A later browser task, after the removal observer, returns the *same* field without typing.
    await driverStep("reinserted field: return the same price subtree", page.evaluate(() => {
      const w = /** @type {Window & { detachedField?: Element }} */ (window);
      /** @type {Element} */ (document.querySelector("#alert-form")).append(/** @type {Element} */ (w.detachedField));
      delete w.detachedField;
    }));
    await driverStep("reinserted field: collect garbage after reinsertion", page.requestGC());
    const readRestored = async (/** @type {string} */ direction) => {
      await driverStep(`reinserted field: wait for Alerts on ${direction}`, page.waitForSelector("#alert-form"));
      return driverStep(`reinserted field: read values on ${direction}`, page.evaluate(() => ({
        sameDocument: /** @type {Window & { originalDocument?: Document }} */ (window).originalDocument === document,
        selected: /** @type {HTMLSelectElement} */ (document.querySelector("#alert-form select")).value,
        above: /** @type {HTMLInputElement} */ (document.querySelector("#alert-form input[name=above]")).value,
      })));
    };
    await driverStep("reinserted field: traverse back to News", page.goBack());
    await driverStep("reinserted field: wait for News on Back", page.waitForFunction(() => document.title === "News | Watchlist"));
    await driverStep("reinserted field: traverse forward to Alerts", page.goForward());
    const forward = await readRestored("Forward");
    await driverStep("reinserted field: collect garbage after a history redraw", page.requestGC());
    await driverStep("reinserted field: follow the News link", page.click('header nav a[href="/news"]'));
    await driverStep("reinserted field: wait for linked News", page.waitForFunction(() => document.title === "News | Watchlist"));
    await driverStep("reinserted field: traverse back to Alerts", page.goBack());
    const back = await readRestored("Back");
    check(name, [forward, back].every((f) => f.sameDocument && f.selected === "SOLR" && f.above === "234.56"), JSON.stringify({ forward, back }));
    const patched = await driverStep("reinserted field: replace the edited form without another input event", page.evaluate(async () => {
      const { patch } = await import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src$="/corten.js"]')).src);
      const form = /** @type {HTMLFormElement} */ (document.querySelector("#alert-form"));
      /** @type {HTMLInputElement} */ (form.querySelector("input[name=above]")).value = "345.67";
      await patch(__html(form.outerHTML));
      return form !== document.querySelector("#alert-form");
    }));
    await driverStep("reinserted field: collect garbage after the patch", page.requestGC());
    await driverStep("reinserted field: leave the patched page", page.click('header nav a[href="/news"]'));
    await driverStep("reinserted field: wait for News after patch", page.waitForFunction(() => document.title === "News | Watchlist"));
    await driverStep("reinserted field: traverse back to patched Alerts", page.goBack());
    const afterPatch = await readRestored("Back after patch");
    check(`${name}: edits carried over to replacement controls still count`,
      patched && afterPatch.sameDocument && afterPatch.selected === "SOLR" && afterPatch.above === "345.67",
      JSON.stringify({ patched, afterPatch }));
  });
}

/**
 * Types in the alert form, leaves the page as `leave` does, presses Back `backs` times and
 * reads the form. A read of /news (other than /news?r=...) is answered as `news` answers it.
 * @param {import("@playwright/test").Browser} browser
 * @param {string} name
 * @param {(route: import("@playwright/test").Route) => Promise<void>} news
 * @param {(p: import("@playwright/test").Page) => Promise<unknown>} leave
 */
export async function typedThrough(browser, name, news, leave, backs = 1) {
  return withPage(browser, name, (p) => {
    const fixture = watchRoute(p, name, (url) => url.pathname === "/news" && !url.searchParams.has("r"),
      (route) => driverStep(`${name}: answer News`, news(route)));
    return withCleanup(async () => {
      await fixture.install();
      await driverStep(`${name}: open Alerts`, p.goto(`${base}/alerts`));
      await driverStep(`${name}: select a stock`, p.selectOption("#alert-form select", "SOLR"));
      await driverStep(`${name}: fill the price`, p.fill("#alert-form input[name=above]", "123.45"));
      await driverStep(`${name}: leave Alerts`, leave(p), 30_000);
      for (let i = 0; i < backs; i++) await driverStep(`${name}: Back ${i + 1}/${backs}`, p.goBack());
      await driverStep(`${name}: wait for Alerts on Back`,
        p.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#alert-form"), null, { timeout: 5000 }));
      return {
        id: await driverStep(`${name}: read the stock on Back`, p.inputValue("#alert-form select")),
        above: await driverStep(`${name}: read the price on Back`, p.inputValue("#alert-form input[name=above]")),
      };
    }, fixture.remove);
  });
}

/** @param {boolean} swaps @param {import("@playwright/test").Browser} browser @param {string} noSwaps */
export async function backToLink(swaps, browser, noSwaps) {
  for (const changed of [false, true]) {
    const name = changed ? "Back does not focus another link in the same place"
      : "Back restores focus and scroll, and Tab goes on to the next story";
    if (!swaps) {
      skip(name, noSwaps);
      continue;
    }
    await withPage(browser, name, async (page) => {
      await driverStep(`${name}: open News`, page.goto(`${base}/news`));
      const sector = "#stories > li:nth-child(2) p a";
      // Make this the first Tab stop. On Back the server draws the ordinary list again.
      const href = await driverStep(`${name}: prepare the sector link`, page.$eval(sector, (el, changed) => {
        const link = /** @type {HTMLAnchorElement} */ (el);
        link.tabIndex = 1;
        if (changed) link.href = "/alerts";
        return link.href;
      }, changed));
      await driverStep(`${name}: Tab to the sector`, page.keyboard.press("Tab"));
      const before = await driverStep(`${name}: scroll away from the focused link`, page.evaluate((sector) => {
        if (document.activeElement !== document.querySelector(sector)) throw Error("Tab missed the sector link");
        scrollTo(0, 100);
        return scrollY;
      }, sector));
      await driverStep(`${name}: follow the link`, page.keyboard.press("Enter"));
      await driverStep(`${name}: wait for the destination`, page.waitForFunction(
        (href) => location.href === href && !navigation.transition && !document.querySelector("main[aria-busy]"), href));
      await driverStep(`${name}: go back`, page.goBack());
      await driverStep(`${name}: wait for News`, page.waitForFunction(
        () => location.pathname === "/news" && !location.search && !navigation.transition && !!document.querySelector("#stories")));
      const back = await driverStep(`${name}: read focus and scroll`, page.evaluate((sector) => ({
        focused: document.activeElement === document.querySelector(sector),
        body: document.activeElement === document.body,
        href: /** @type {HTMLAnchorElement} */ (document.querySelector(sector)).href,
        y: scrollY,
      }), sector));
      if (changed) return check(name, back.href !== href && back.body, JSON.stringify(back));
      await driverStep(`${name}: Tab after Back`, page.keyboard.press("Tab"));
      const next = await driverStep(`${name}: read the next Tab stop`, page.evaluate(
        () => document.activeElement === document.querySelector("#stories > li:nth-child(3) h3 a")));
      check(name, back.href === href && back.focused && before > 0 && back.y === before && next, JSON.stringify({ before, back, next }));
    });
  }
}

export async function history(swaps, browser, noSwaps, errors) {
  await detachedScreens(browser);
  // Back to a page the runtime swapped in puts back what the user typed or chose there, as the
  // browser does without the script; the page is still drawn again from the server.
  if (swaps) {
    await reinsertedField(browser);
    if (browser.browserType().name() === "chromium") await reinsertedField(browser, true);
    await reportChecksAfter((check) => withPage(browser, "history typed fields", async (typedPage) => {
      await typedPage.goto(`${base}/alerts`);
      const drawn = await typedPage.inputValue("#alert-form select");
      await typedPage.selectOption("#alert-form select", "SOLR");
      await typedPage.fill("#alert-form input[name=above]", "123.45");
      let documents = 0;
      let reads = 0;
      typedPage.on("request", (r) => r.resourceType() === "document" && documents++);
      // The page is read again from the server, not kept.
      typedPage.on("request", (r) => new URL(r.url()).pathname === "/alerts" && r.headers()["corten"] === "nav" && reads++);
      await typedPage.click('header nav a[href="/news"]');
      await typedPage.waitForFunction(() => document.title === "News | Watchlist");
      await typedPage.goBack();
      await typedPage.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#alert-form"), null, { timeout: 5000 });
      const back = {
        id: await typedPage.inputValue("#alert-form select"),
        above: await typedPage.inputValue("#alert-form input[name=above]"),
        documents,
        reads,
      };
      check(
        "back to a page the runtime swapped in puts back what the user typed and chose there",
        drawn !== "SOLR" && back.id === "SOLR" && back.above === "123.45" && back.documents === 0 && back.reads === 1,
        JSON.stringify({ drawn, ...back }),
      );
    }));
    /**
     * A page whose /alerts answers are changed on their way from the server, by request count.
     * @param {string} name
     * @param {(body: string, nth: number) => string} change
     * @param {(page: import("@playwright/test").Page, record: typeof check) => Promise<void>} run
     */
    const changed = (name, change, run) => reportChecksAfter((record) => withPage(browser, name, (p) => {
      let nth = 0;
      const fixture = watchRoute(p, name, (url) => url.pathname === "/alerts", async (route) => {
        if (route.request().method() !== "GET") return driverStep(`${name}: forward request`, route.fallback());
        const res = await driverStep(`${name}: fetch Alerts`, route.fetch({ headers: { ...route.request().headers(), "accept-encoding": "identity" } }));
        const headers = res.headers();
        delete headers["content-encoding"];
        delete headers["content-length"];
        const body = change(await driverStep(`${name}: read Alerts`, res.text()), nth++);
        await driverStep(`${name}: deliver Alerts`, route.fulfill({ status: res.status(), headers, body }));
      });
      return withCleanup(async () => {
        await fixture.install();
        await p.goto(`${base}/alerts`);
        await run(p, record);
      }, fixture.remove);
    }));
    /** Types in the alert form, goes to the news page and back, and reads the form. @param {import("@playwright/test").Page} p */
    const typeAndBack = async (p) => {
      await p.selectOption("#alert-form select", "SOLR");
      await p.fill("#alert-form input[name=above]", "123.45");
      await p.click('header nav a[href="/news"]');
      await p.waitForFunction(() => document.title === "News | Watchlist");
      await p.goBack();
      await p.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#alert-form"), null, { timeout: 5000 });
      return { id: await p.inputValue("#alert-form select"), above: await p.inputValue("#alert-form input[name=above]") };
    };
    // A field marked autocomplete="off" is drawn as the server draws it, as the browser does; the
    // form's other field is put back.
    await changed("history autocomplete off", (body) => body.replace('name="above"', 'name="above" autocomplete="off"'), async (offPage, check) => {
      const off = await offPage.evaluate(() => document.querySelector("#alert-form input[name=above]")?.getAttribute("autocomplete"));
      const offBack = await typeAndBack(offPage);
      check('back to a page puts back its fields but one autocomplete="off" marks', off === "off" && offBack.id === "SOLR" && offBack.above === "", JSON.stringify({ off, ...offBack }));
    });
    // A field the server now draws otherwise (its value, here) keeps what the server draws; the
    // others are put back.
    await changed("history changed server value", (body, nth) => (nth ? body.replace(/(name="above"[^>]*?value=")[^"]*"/, '$199"') : body), async (otherPage, check) => {
      const otherBack = await typeAndBack(otherPage);
      check("back to a page leaves a field the server now draws otherwise as the server draws it", otherBack.id === "SOLR" && otherBack.above === "99", JSON.stringify(otherBack));
    });
    // As the browser does: a form marked autocomplete="off" keeps none of its fields, and a
    // password is never put back, even one drawn the same.
    await changed("history form autocomplete off", (body) => body.replace('<form id="alert-form"', '<form id="alert-form" autocomplete="off"'), async (offFormPage, check) => {
      const offForm = await offFormPage.evaluate(() => document.querySelector("#alert-form")?.getAttribute("autocomplete"));
      const offFormBack = await typeAndBack(offFormPage);
      check('back to a page puts back no field of a form marked autocomplete="off"', offForm === "off" && offFormBack.id !== "SOLR" && offFormBack.above === "", JSON.stringify({ offForm, ...offFormBack }));
    });
    await changed("history password", (body) => body.replace(/<input type="text"([^>]*?name="above")/, '<input type="password"$1'), async (passwordPage, check) => {
      const password = await passwordPage.evaluate(() => document.querySelector("#alert-form input[name=above]")?.getAttribute("type"));
      const passwordBack = await typeAndBack(passwordPage);
      check("back to a page puts back its fields but a password", password === "password" && passwordBack.id === "SOLR" && passwordBack.above === "", JSON.stringify({ password, ...passwordBack }));
    });
    // A checkbox and a radio the user changed are put back; a select whose options the server
    // changed keeps what the server draws, and the other fields are put back.
    // A checkbox the server draws with another value is left as drawn too (one with an id, so it is
    // found by the id whatever its value and only how it was drawn tells the two apart).
    const choices = '<input type="checkbox" name="notify" value="email"><input type="checkbox" id="digest" name="digest" value="daily"><input type="radio" name="tone" value="calm" checked><input type="radio" name="tone" value="loud">';
    await changed("history changed choices", (body, nth) => {
      const page = body.replace('<button id="save-alert">', `${choices}<button id="save-alert">`);
      return nth ? page.replace('<option value="VTGO">Vertigo Robotics (VTGO)</option>', "").replace('id="digest" name="digest" value="daily"', 'id="digest" name="digest" value="weekly"') : page;
    }, async (choicePage, check) => {
      await choicePage.check("#alert-form [name=notify]");
      await choicePage.check("#alert-form [name=digest]");
      await choicePage.check("#alert-form [name=tone][value=loud]");
      const choiceBack = await typeAndBack(choicePage);
      const choice = await choicePage.evaluate(() => ({
        notify: /** @type {HTMLInputElement | null} */ (document.querySelector("#alert-form [name=notify]"))?.checked,
        digest: /** @type {HTMLInputElement | null} */ (document.querySelector("#alert-form [name=digest]"))?.checked,
        tone: /** @type {HTMLInputElement | null} */ (document.querySelector("#alert-form [name=tone]:checked"))?.value,
        options: document.querySelectorAll("#alert-form select option").length,
      }));
      check(
        "back to a page puts back a checkbox and a radio, and leaves a select whose options changed and a checkbox whose value changed as the server draws them",
        choice.notify === true && choice.digest === false && choice.tone === "loud" && choice.options === 7 && choiceBack.id === "ACME" && choiceBack.above === "123.45",
        JSON.stringify({ ...choice, ...choiceBack }),
      );
    });
    // A file chosen is never put back, as the browser does; the page's other fields are, and the
    // fields are in place before the page's own elements connect (one here reads a field as it does).
    await changed("history file field", (body) => body.replace('<button id="save-alert">', '<input type="file" name="doc"><read-field></read-field><button id="save-alert">'), async (filePage, check) => {
      await driverStep("history file field: install init script", filePage.addInitScript(() =>
        customElements.define(
          "read-field",
          class extends HTMLElement {
            connectedCallback() {
              (/** @type {any} */ (window)).__readAtConnect = /** @type {HTMLInputElement | null} */ (this.closest("form")?.querySelector("[name=above]"))?.value;
            }
          },
        ),
      ));
      await filePage.reload();
      /** @type {string[]} */
      const fileErrors = [];
      filePage.on("pageerror", (e) => fileErrors.push(e.message));
      await filePage.setInputFiles("#alert-form [name=doc]", { name: "note.txt", mimeType: "text/plain", buffer: Buffer.from("note") });
      const fileBack = await typeAndBack(filePage);
      const fileAfter = await filePage.evaluate(() => ({
        files: /** @type {HTMLInputElement | null} */ (document.querySelector("#alert-form [name=doc]"))?.files?.length,
        atConnect: (/** @type {any} */ (window)).__readAtConnect,
        main: location.pathname === "/alerts" && !!document.querySelector("main #alert-form"),
      }));
      check(
        "back to a page puts back no file, the other fields before the page's elements connect",
        fileAfter.main && fileAfter.files === 0 && fileAfter.atConnect === "123.45" && fileBack.above === "123.45" && !fileErrors.length,
        JSON.stringify({ ...fileAfter, ...fileBack, fileErrors }),
      );
    });
    // A value a script set, with no input or change event, is not put back; what the user chose is.
    await changed("history scripted value", (body) => body, async (scriptPage, check) => {
      await scriptPage.selectOption("#alert-form select", "SOLR");
      await scriptPage.evaluate(() => {
        /** @type {HTMLInputElement} */ (document.querySelector("#alert-form input[name=above]")).value = "5";
      });
      await scriptPage.click('header nav a[href="/news"]');
      await scriptPage.waitForFunction(() => document.title === "News | Watchlist");
      await scriptPage.goBack();
      await scriptPage.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#alert-form"), null, { timeout: 5000 });
      const scripted = { id: await scriptPage.inputValue("#alert-form select"), above: await scriptPage.inputValue("#alert-form input[name=above]") };
      check("back to a page puts back what the user chose and not a value a script set", scripted.id === "SOLR" && scripted.above === "", JSON.stringify(scripted));
    });
    // A value a script set and then dispatched input and change for, as a typed field sends, is.
    await changed("history dispatched edit", (body) => body, async (toldPage, check) => {
      await toldPage.evaluate(() => {
        const above = /** @type {HTMLInputElement} */ (document.querySelector("#alert-form input[name=above]"));
        above.value = "7";
        above.dispatchEvent(new Event("input", { bubbles: true }));
        above.dispatchEvent(new Event("change", { bubbles: true }));
      });
      await toldPage.click('header nav a[href="/news"]');
      await toldPage.waitForFunction(() => document.title === "News | Watchlist");
      await toldPage.goBack();
      await toldPage.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#alert-form") && !document.querySelector("main[aria-busy]"), null, { timeout: 5000 });
      const told = await toldPage.inputValue("#alert-form input[name=above]");
      check("back to a page puts back a value a script set and dispatched input and change for", told === "7", told);
    });
    // A form with a control named like one of a form's own methods is still read by the form's:
    // leaving it swaps the page in and Back puts back what was typed. (Playwright's own select
    // and checks call getAttribute on the form, so only the text field is typed in, by keys.)
    await changed("history shadowed form", (body) => body.replace(/(<form id="alert-form"[^>]*>)/, '$1<input type="hidden" name="getAttribute" value="x">'), async (shadowPage, check) => {
      /** @type {string[]} */
      const shadowErrors = [];
      shadowPage.on("pageerror", (e) => shadowErrors.push(e.message));
      await shadowPage.focus("#alert-form input[name=above]");
      await driverStep("history: shadowPage: press", shadowPage.keyboard.press("ControlOrMeta+a"), 30_000);
      await shadowPage.keyboard.type("123.45");
      await shadowPage.click('header nav a[href="/news"]');
      const shadowLeft = await shadowPage.waitForFunction(() => document.title === "News | Watchlist" && !document.querySelector("#alert-form"), null, { timeout: 5000 }).then(() => true, () => false);
      await shadowPage.goBack();
      await shadowPage.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#alert-form"), null, { timeout: 5000 });
      const shadowAbove = await shadowPage.evaluate(() => /** @type {HTMLInputElement | null} */ (document.querySelector("#alert-form input[name=above]"))?.value);
      check("back to a page puts back what was typed in a form with a control named getAttribute", shadowLeft && shadowAbove === "123.45" && !shadowErrors.length, JSON.stringify({ shadowLeft, shadowAbove, shadowErrors }));
    });
    // More fields typed in than the runtime looks up one by one (it walks the page's fields once):
    // each is found again, by id or by name and place among fields of one name.
    await changed("history many fields", (body) =>
      body.replace(
        '<button id="save-alert">',
        Array.from({ length: 70 }, (_, i) => `<input id="many-${i}" name="m${i}">`).join("") + '<input name="many">'.repeat(20) + '<button id="save-alert">',
      ), async (manyPage, check) => {
      await manyPage.evaluate(() => {
        const typed = [...document.querySelectorAll('#alert-form [id^="many-"]'), ...[...document.querySelectorAll('#alert-form [name="many"]')].filter((_, i) => i % 2)];
        for (const f of /** @type {HTMLInputElement[]} */ (typed)) {
          f.value = `typed ${f.id || [...document.querySelectorAll('[name="many"]')].indexOf(f)}`;
          f.dispatchEvent(new Event("input", { bubbles: true }));
        }
      });
      await driverStep("many edited fields: detach an edited field after overflow", manyPage.evaluate(() => {
        const f = /** @type {HTMLInputElement} */ (document.querySelector("#many-69"));
        /** @type {Window & { manyDetached?: HTMLInputElement }} */ (window).manyDetached = f;
        f.remove();
      }));
      await driverStep("many edited fields: return the same field without a new event", manyPage.evaluate(() => {
        const w = /** @type {Window & { manyDetached?: HTMLInputElement }} */ (window);
        document.querySelector("#alert-form")?.append(/** @type {HTMLInputElement} */ (w.manyDetached));
        delete w.manyDetached;
      }));
      await driverStep("many edited fields: collect garbage before history capture", manyPage.requestGC());
      await manyPage.click('header nav a[href="/news"]');
      await manyPage.waitForFunction(() => document.title === "News | Watchlist");
      await manyPage.goBack();
      await manyPage.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#many-69"), null, { timeout: 5000 });
      const many = await manyPage.evaluate(() => {
        const ids = [...document.querySelectorAll('#alert-form [id^="many-"]')].filter((f) => /** @type {HTMLInputElement} */ (f).value !== `typed ${f.id}`).length;
        const named = [...document.querySelectorAll('#alert-form [name="many"]')].filter((f, i) => /** @type {HTMLInputElement} */ (f).value !== (i % 2 ? `typed ${i}` : "")).length;
        return { ids: document.querySelectorAll('[id^="many-"]').length, idsWrong: ids, namedWrong: named };
      });
      check("back to a page puts back what was typed in more fields than are looked up one by one", many.ids === 70 && !many.idsWrong && !many.namedWrong, JSON.stringify(many));
    });
    /** @param {import("@playwright/test").Page} p */
    const toNewsPlain = async (p) => {
      await p.click('header nav a[href="/news"]');
      await p.waitForFunction(() => document.title === "News | Watchlist");
    };
    /** @param {import("@playwright/test").Page} p */
    const toNews = async (p) => {
      await p.click('header nav a[href="/news"]');
      await p.waitForFunction(() => location.search.startsWith("?r=") && document.title === "News | Watchlist");
    };
    // The page left is recorded under its own entry, not the one a link pushed and its redirect
    // replaced: by the server naming the place (corten-location) or by an HTTP redirect.
    const named = await typedThrough(browser, "history server redirect",
      (route) => (route.request().headers()["corten"] ? route.fulfill({ status: 200, headers: { "corten-location": "/news?r=1" }, body: "" }) : route.fallback()),
      toNews,
    );
    check("back to a page puts back what was typed there after a link the server sent elsewhere", named.id === "SOLR" && named.above === "123.45", JSON.stringify(named));
    const redirected = await typedThrough(browser, "history HTTP redirect", (route) => route.fulfill({ status: 303, headers: { location: "/news?r=2" } }), toNews);
    check("back to a page puts back what was typed there after a link that redirected", redirected.id === "SOLR" && redirected.above === "123.45", JSON.stringify(redirected));
    // A second link followed before the first one's page arrives: the page left is recorded under
    // its own entry, not the one the first link pushed.
    const hurried = await typedThrough(browser, "history second pending link",
      async (route) => {
        await new Promise((done) => setTimeout(done, 1500));
        await route.fallback().catch(() => {});
      },
      async (p) => {
        await p.click('header nav a[href="/news"]');
        await p.waitForFunction(() => location.pathname === "/news");
        await p.click('header nav a[href="/"]');
        await p.waitForFunction(() => location.pathname === "/" && !document.querySelector("#alert-form"));
      },
      2,
    );
    check("back to a page puts back what was typed there after a second link followed before the first page arrived", hurried.id === "SOLR" && hurried.above === "123.45", JSON.stringify(hurried));
    // Forward and Back again: the page is recorded again as it is left by a traverse, with what was
    // typed after the first Back.
    const again = await typedThrough(browser, "history Forward and Back",
      (route) => route.fallback(),
      async (p) => {
        await p.click('header nav a[href="/news"]');
        await p.waitForFunction(() => document.title === "News | Watchlist");
        await p.goBack();
        await p.waitForFunction(() => location.pathname === "/alerts" && !!document.querySelector("#alert-form"));
        await p.fill("#alert-form input[name=above]", "77.5");
        await p.goForward();
        await p.waitForFunction(() => document.title === "News | Watchlist");
      },
    );
    check("back to a page after forward and back again puts back what was typed there", again.id === "SOLR" && again.above === "77.5", JSON.stringify(again));
    // An entry the runtime did not make (a link to a place on the page) shows the same page, so
    // what was typed is recorded under it when a link leaves it.
    const placed = await typedThrough(browser, "history fragment entry",
      (route) => route.fallback(),
      async (p) => {
        await p.evaluate(() => {
          const to = document.createElement("a");
          to.id = "to-form";
          to.href = "#alert-form";
          to.textContent = "To the form";
          /** @type {Element} */ (document.querySelector("main")).append(to);
        });
        await p.click("#to-form");
        await p.waitForFunction(() => location.hash === "#alert-form");
        await toNewsPlain(p);
      },
    );
    check("back to a place on a page after a link puts back what was typed there", placed.id === "SOLR" && placed.above === "123.45", JSON.stringify(placed));
    // Back while a link's page is on its way redraws the page on screen with what was typed.
    const early = await typedThrough(browser, "history Back during a pending read",
      async (route) => {
        await new Promise((done) => setTimeout(done, 1500));
        await route.fallback().catch(() => {});
      },
      async (p) => {
        await p.click('header nav a[href="/news"]');
        await p.waitForFunction(() => location.pathname === "/news");
      },
    );
    check("back before a link's page arrives keeps what was typed", early.id === "SOLR" && early.above === "123.45", JSON.stringify(early));
    // A field the server now draws as another kind (a password) is not given what was typed.
    await changed("history changed field type", (body, nth) => (nth ? body.replace(/(name="above"[^>]*?)type="text"|type="text"([^>]*?name="above")/, (m) => m.replace('type="text"', 'type="password"')) : body), async (kindPage, check) => {
      /** @type {string[]} */
      const kindErrors = [];
      kindPage.on("pageerror", (e) => kindErrors.push(e.message));
      const kindBack = await typeAndBack(kindPage);
      const kind = await kindPage.evaluate(() => document.querySelector("#alert-form input[name=above]")?.getAttribute("type"));
      check("back to a page leaves a field the server now draws as another kind empty", kind === "password" && kindBack.id === "SOLR" && kindBack.above === "" && !kindErrors.length, JSON.stringify({ kind, ...kindBack, kindErrors }));
    });
  } else {
    for (const name of [
      "back and forward preserve both a still-live dirty field and one detached and returned between tasks",
      "back to a page the runtime swapped in puts back what the user typed and chose there",
      'back to a page puts back its fields but one autocomplete="off" marks',
      "back to a page leaves a field the server now draws otherwise as the server draws it",
      'back to a page puts back no field of a form marked autocomplete="off"',
      "back to a page puts back its fields but a password",
      "back to a page puts back a checkbox and a radio, and leaves a select whose options changed and a checkbox whose value changed as the server draws them",
      "back to a page puts back no file, the other fields before the page's elements connect",
      "back to a page puts back what the user chose and not a value a script set",
      "back to a page puts back a value a script set and dispatched input and change for",
      "back to a page puts back what was typed in a form with a control named getAttribute",
      "back to a page puts back what was typed in more fields than are looked up one by one",
      "back to a page puts back what was typed there after a link the server sent elsewhere",
      "back to a page puts back what was typed there after a link that redirected",
      "back to a page puts back what was typed there after a second link followed before the first page arrived",
      "back to a page after forward and back again puts back what was typed there",
      "back to a place on a page after a link puts back what was typed there",
      "back before a link's page arrives keeps what was typed",
      "back to a page leaves a field the server now draws as another kind empty",
    ])
      skip(name, noSwaps);
  }
  // The submit failed on purpose above; the browser logs that request.
  const unexpected = errors.filter((e) => !e.includes("ERR_INTERNET_DISCONNECTED"));
  check("no console errors", unexpected.length === 0, unexpected.join(" | "));
  errors.length = 0;
}
