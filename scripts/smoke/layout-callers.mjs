import { base, check, driverStep, skip, withContext, openPage } from "./helpers.mjs";

/**
 * A layout with a stream of the visitor's beside `<main>`, whether a layout read looks them up,
 * another caller or no one (`/smoke/guest`): after a write that changed who is asking, the next page
 * is drawn for whoever asks now, with nothing of the last guest's still open around `<main>`. So a
 * write that changed any cookie loads it in full. One that changed none, and any in a layout that
 * holds no stream, leaves the document, the layout's elements and their streams as they are.
 * @param {import("@playwright/test").Browser} browser @param {boolean} signsIn @param {boolean} swaps @param {string} noSwaps
 */
export async function layoutCallers(browser, signsIn, swaps, noSwaps) {
  /** Whether the layout at `path` holds no stream (one may be inside `<main>`). @param {string} path */
  const unstreamed = (path) => /-(still|inside)$/.test(path);
  /** Whether `page` is the document the tab opened. @param {import("@playwright/test").Page} page */
  const kept = (page) => page.evaluate(() => /** @type {any} */ (window).__marker === 1);
  /**
   * Does `act`, which leads to a page, and waits until its `<main>` is in: swapped into this document,
   * or in one that loaded. Says so when none was in 10 s: what follows is then the page before it.
   * @param {import("@playwright/test").Page} page @param {() => Promise<unknown>} act
   */
  const drawn = async (page, act) => {
    await page.evaluate(() => void (/** @type {any} */ (document.querySelector("main > *")).__left = true));
    await act();
    await page.waitForFunction(() => {
      const first = /** @type {any} */ (document.querySelector("main > *"));
      return first && !first.__left && document.readyState === "complete";
    }, null, { timeout: 10_000 }).catch(() => console.log("late: no page was drawn within 10 s of the act, so the next check reads the one before it"));
  };
  /**
   * A tab at `path` as `guest`, with its stream open where the layout has one.
   * @param {string} name @param {string} path @param {string | null} guest
   * @param {(tab: { page: import("@playwright/test").Page, press: (what: string) => Promise<void>, follow: (path: string) => Promise<void>, line: (who: string) => Promise<string>, streams: () => number, same: () => Promise<boolean> }) => Promise<void>} run
   */
  const tab = (name, path, guest, run) =>
    withContext(browser, name, async (context) => {
      if (guest) await driverStep(`${name}: set the guest`, context.addCookies([{ name: "guest", value: guest, url: base }]));
      const page = await openPage(context, name);
      let opened = 0;
      page.on("request", (r) => {
        if (new URL(r.url()).pathname === "/smoke/guest/line" && r.method() === "GET") opened += 1;
      });
      await page.goto(`${base}${path}`);
      await page.evaluate(() => {
        /** @type {any} */ (window).__marker = 1;
        /** @type {any} */ (document.querySelector("header")).__marker = 1;
      });
      let last = 0;
      /** What the page shows once the next line is said to every open stream: `who`'s, or in 5 s what is there. @param {string} who */
      const line = async (who) => {
        const answer = await driverStep(`${name}: say a line`, context.request.post(`${base}/smoke/guest/line`, { headers: { origin: base }, maxRedirects: 0 }));
        if (answer.status() !== 303) throw new Error(`${name}: the line was answered ${answer.status()}`);
        // A stream opened after the line says it as it opens.
        await page.waitForFunction(([last, who]) => {
          const said = /^Line (\d+) for (.*)$/.exec(document.querySelector("#guest-line")?.textContent ?? "");
          return said && Number(said[1]) > Number(last) && said[2] === who;
        }, [last, who], { timeout: 5000 }).catch(() => {});
        const text = (await page.textContent("#guest-line")) ?? "";
        last = Number(/\d+/.exec(text)?.[0] ?? last);
        return text;
      };
      if (!unstreamed(path)) await line(guest ?? "no one");
      await run({
        page,
        line,
        streams: () => opened,
        // One answered in place draws no page: its form is busy until the answer is in.
        press: async (what) => {
          const click = () => page.click(`main button:text-is("${what}")`);
          if (!what.endsWith("-in-place")) return drawn(page, click);
          await click();
          await page.waitForFunction(() => !document.querySelector("[aria-busy]"), null, { timeout: 5000 });
        },
        follow: (path) => drawn(page, () => page.click(`main a[href="${path}"]`)),
        same: () => page.evaluate(() => /** @type {any} */ (window).__marker === 1 && /** @type {any} */ (document.querySelector("header")).__marker === 1),
      });
    });

  const cookies = "the browser does not send Secure cookies over http";
  /** @type {[string, string, string, string[], string][]} */
  const changes = [
    ["signing out", "/smoke/guest", "out", [], "no one"],
    ["signing in over someone", "/smoke/guest", "bob", [], "bob"],
    ["signing out to a page for everyone", "/smoke/guest", "out-to-everyone", [], "no one"],
    ["signing out from one page for everyone to another", "/smoke/guest/everyone", "out-to-everyone", [], "no one"],
    ["signing out with a patch, at the next page", "/smoke/guest", "out-in-place", ["/smoke/guest"], "no one"],
    ["signing out with a patch, at the next page for everyone", "/smoke/guest", "out-in-place", ["/smoke/guest/everyone"], "no one"],
    ["signing out with the write's own page, at the next page", "/smoke/guest", "out-with-page", ["/smoke/guest"], "no one"],
  ];
  // Where the page does not name the guest: no layout read, one that looks no one up, or one that
  // looks up another caller, the same for every guest. The stream is a live region's or a script's
  // own (`on:connect`), beside a read that names the guest too.
  for (const [around, layout] of [
    ["none-live", "a layout with a live region and no read"],
    ["banner-live", "a layout with a live region and a read that looks no one up"],
    ["tenant-live", "a layout with a live region and a read of a caller all guests share"],
    ["none-connect", "a layout with a script's subscription and no read"],
    ["who-connect", "a layout with a script's subscription and a read of the guest"],
  ]) {
    const path = `/smoke/guest/in/${around}`;
    changes.push([`signing out in ${layout}`, path, "out", [], "no one"]);
    changes.push([`signing in over someone in ${layout}`, path, "bob", [], "bob"]);
    changes.push([`signing out with a patch in ${layout}, at the next page`, path, "out-in-place", [path], "no one"]);
  }
  // Between pages for everyone: neither the handler it is sent on to nor a name says who is asking.
  changes.push(["signing out with a form sent on to another handler, at the next page", "/smoke/guest/everyone", "out-resent", ["/smoke/guest/everyone"], "no one"]);
  for (const [how, path, what, then, who] of changes) {
    const name = `${how} closes the last guest's stream, and the layout streams for ${who}`;
    if (!signsIn) {
      skip(name, cookies);
      continue;
    }
    await tab(name, path, "ann", async ({ page, line, press, follow }) => {
      const first = await line("ann");
      await press(what);
      // The write's own page, or its patch, is drawn in this document: only the next page loads.
      const stays = !then.length || (await kept(page));
      for (const next of then) await follow(next);
      const after = await line(who);
      check(name, first.endsWith("for ann") && stays && after.endsWith(`for ${who}`), JSON.stringify({ first, stays, after, at: new URL(page.url()).pathname }));
    });
  }

  // The runtime sees the page such a redirect leads to, not what its answer said: that page loads in
  // full, one refused or failed too, at its own address.
  for (const method of ["post", "get"]) {
    for (const to of ["none-live", "missing", "failing"]) {
      const name = `signing out by a ${method} form and a redirect the handler makes itself loads the page it leads to in full (${to})`;
      if (!signsIn || !swaps) {
        skip(name, signsIn ? noSwaps : cookies);
        continue;
      }
      await tab(name, "/smoke/guest/in/none-live", "ann", async ({ page, line, press }) => {
        await page.evaluate((method) => {
          for (const form of document.forms) if (form.action.includes("/smoke/guest/out/")) form.method = method;
        }, method);
        await press(to);
        const [stays, at] = [await kept(page), new URL(page.url()).pathname];
        const after = to === "none-live" ? await line("no one") : "";
        check(name, !stays && at === `/smoke/guest/in/${to}` && (after === "" || after.endsWith("for no one")), JSON.stringify({ stays, at, after }));
      });
    }
  }
  // The page after it is as one opened by a link: a reload would put back the scroll of the page left
  // and, in Firefox, what was typed in it.
  for (const [how, path, what] of /** @type {const} */ ([
    ["to another page", "/smoke/guest", "out-to-everyone"],
    ["to the same page", "/smoke/guest", "out"],
    ["by a redirect the handler makes itself, to another page", "/smoke/guest/everyone", "none-live"],
    ["by a redirect the handler makes itself, to the same page", "/smoke/guest/in/none-live", "none-live"],
  ])) {
    const anew = `the page after signing out ${how} opens at its top, with none of what the last guest typed`;
    const byHand = what === "none-live";
    // No cookie is needed for one the handler makes itself: the runtime loads its page in full either way.
    if ((!signsIn && !byHand) || (byHand && !swaps)) {
      skip(anew, signsIn ? noSwaps : cookies);
      continue;
    }
    await tab(anew, path, signsIn ? "ann" : null, async ({ page, press }) => {
      await page.setViewportSize({ width: 600, height: 200 });
      await page.fill("textarea", "ann's draft");
      // Again until it is there: the smaller window may not be laid out yet.
      await page.waitForFunction(() => (scrollTo(0, document.documentElement.scrollHeight), scrollY > 100));
      await page.evaluate((what) => {
        // Pressed by script, where the page is: a click scrolls to the button first.
        addEventListener("pagehide", () => sessionStorage.setItem("left-at", String(scrollY)));
        /** @type {any} */ (window).__press = () => [...document.querySelectorAll("main button")].find((b) => b.textContent === what)?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
      }, what);
      await drawn(page, () => page.evaluate(() => /** @type {any} */ (window).__press()));
      // The browser puts a scroll or a field back by the time the page has loaded, or just after.
      await page.waitForTimeout(400);
      const [stays, leftAt] = [await kept(page), Number(await page.evaluate(() => sessionStorage.getItem("left-at")))];
      const [y, typed] = [await page.evaluate(() => scrollY), await page.inputValue("textarea")];
      check(anew, !stays && leftAt > 100 && y === 0 && typed === "", JSON.stringify({ stays, leftAt, y, typed }));
    });
  }

  // Scrolls to the bottom, types a draft and presses `what` by script, which a click would scroll to.
  /** @param {import("@playwright/test").Page} page @param {string} what */
  const pressBelow = async (page, what) => {
    await page.setViewportSize({ width: 600, height: 200 });
    await page.fill("textarea", "ann's draft");
    await page.waitForFunction(() => (scrollTo(0, document.documentElement.scrollHeight), scrollY > 100));
    const from = await page.evaluate(() => ({ y: scrollY, entries: history.length }));
    await drawn(page, () => page.evaluate((what) => void [...document.querySelectorAll("main button")].find((b) => b.textContent === what)?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true })), what));
    await page.waitForTimeout(400);
    const now = await page.evaluate(() => {
      const foot = document.querySelector("#guest-foot");
      // In view, or lower by the stream's line, which comes above it once the page has opened.
      const { top = -1, bottom = 0 } = foot?.getBoundingClientRect() ?? {};
      return { y: scrollY, at: location.href.slice(location.origin.length), seen: top >= 0 && bottom <= innerHeight + 60, target: foot?.matches(":target"), typed: document.querySelector("textarea")?.value, theme: document.documentElement.dataset.theme, entries: history.length };
    });
    return { ...now, from: from.y, added: now.entries - from.entries, stays: await kept(page) };
  };
  const place = "a place on a page a changed cookie loads in full is where that page opens, with none of what was typed";
  if (!swaps) skip(place, noSwaps);
  else await tab(place, "/smoke/guest", signsIn ? "ann" : null, async ({ page }) => {
    const now = await pressBelow(page, "to-place");
    check(place, !now.stays && now.at === "/smoke/guest#guest-foot" && now.seen && now.target === true && now.typed === "" && now.added === 1, JSON.stringify(now));
  });

  const returned = "the page Back returns to first after a patch that changed a cookie opens at its top, with none of what was typed";
  if (!signsIn || !swaps) skip(returned, signsIn ? noSwaps : cookies);
  else await tab(returned, "/smoke/guest", "ann", async ({ page, press, line }) => {
    await page.setViewportSize({ width: 600, height: 200 });
    await page.fill("textarea", "ann's draft");
    await page.waitForFunction(() => (scrollTo(0, document.documentElement.scrollHeight), scrollY > 100));
    // Followed by script, where the page is.
    await drawn(page, () => page.evaluate(() => /** @type {HTMLElement | null} */ (document.querySelector('main a[href="/smoke/guest/everyone"]'))?.click()));
    await press("out-in-place");
    const stayed = await kept(page);
    await drawn(page, () => page.evaluate(() => history.back()));
    await page.waitForTimeout(400);
    const now = { stayed, stays: await kept(page), at: new URL(page.url()).pathname, y: await page.evaluate(() => scrollY), typed: await page.inputValue("textarea"), after: await line("no one") };
    check(returned, stayed && !now.stays && now.at === "/smoke/guest" && now.y === 0 && now.typed === "" && now.after.endsWith("for no one"), JSON.stringify(now));
  });

  // Where nothing beside `<main>` streams, whoever asks: a page that loads in full as another
  // attribute is on `<html>` keeps the visitor's place, as a reload does (WebKit's starts at the top
  // where the write led to the page's own address).
  for (const [how, what, at] of [["to the same page", "theme", ""], ["to a place on it", "to-place", "#guest-foot"]]) {
    const keeps = `a write ${how} whose <html> differs loads it in full where the visitor was, in a layout with no stream`;
    const top = !at && browser.browserType().name() === "webkit";
    if (!swaps) {
      skip(keeps, noSwaps);
      continue;
    }
    const path = "/smoke/guest/in/none-still";
    await tab(keeps, path, signsIn ? "ann" : null, async ({ page }) => {
      await page.route(`**${path}`, async (route) => {
        const response = await route.fetch({ headers: { ...route.request().headers(), "accept-encoding": "identity" } });
        await route.fulfill({ response, body: (await response.text()).replace("<html ", '<html data-theme="dark" ') });
      });
      const now = await pressBelow(page, what);
      check(keeps, !now.stays && now.theme === "dark" && now.at === path + at && Math.abs(now.y - (top ? 0 : now.from)) < 2 && now.target === !!at, JSON.stringify(now));
    });
  }

  // Firefox does not say that the user stayed at a `beforeunload` prompt.
  const silent = browser.browserType().name() === "firefox";
  const stayed = "a page that stays, as the user kept it from loading in full at a place, has that place's address (in Firefox without its place)";
  if (!swaps) skip(stayed, noSwaps);
  else await tab(stayed, "/smoke/guest", signsIn ? "ann" : null, async ({ page }) => {
    const asked = page.waitForEvent("dialog", { timeout: 8000 });
    await page.evaluate(() => addEventListener("beforeunload", (event) => event.preventDefault()));
    const pressed = page.click('main button:text-is("to-place")', { noWaitAfter: true });
    await (await asked).dismiss();
    await pressed;
    const at = () => page.url().slice(base.length);
    for (let n = 0; n < 20 && !at().includes("#"); n++) await page.waitForTimeout(100);
    check(stayed, (await kept(page)) && at() === `/smoke/guest${silent ? "?" : "#guest-foot"}`, at());
  });

  // The fetch before the full load has the page drawn once, notice and all: the page loaded in its
  // place draws it too, once, and says it in no event.
  /** @type {[string, string, string, string, (tab: { page: import("@playwright/test").Page, press: (what: string) => Promise<void>, follow: (path: string) => Promise<void> }) => Promise<unknown>][]} */
  const saying = [
    ["the write that signs out", "/smoke/guest/in/none-live", "out-said", "Signed out", async () => {}],
    ["a write after a sign-out with a patch", "/smoke/guest/in/none-live", "save", "Saved", ({ press }) => press("out-in-place")],
    ["a write sent on to another", "/smoke/guest/in/none-live", "save-resent", "Saved", async () => {}],
    ["a write after a sign-out whose answer fetch refuses", "/smoke/guest/in/none-live", "save", "Saved", async ({ page, press }) => {
      await page.route("**/smoke/guest/write/out-in-place*", (route) => route.abort());
      await press("out-in-place");
    }],
    ["a write after a link cut a sign-out off", "/smoke/guest/in/none-live", "save", "Saved", async ({ page, follow }) => {
      await page.route("**/smoke/guest/write/out-in-place*", () => {});
      const sent = page.waitForRequest((r) => r.url().includes("/smoke/guest/write/out-in-place"), { timeout: 5000 });
      await page.click('main button:text-is("out-in-place")');
      await sent;
      await follow("/smoke/guest/in/none-live");
    }],
    ["a write whose page names another guest", "/smoke/guest", "save", "Saved", ({ page }) => page.context().addCookies([{ name: "guest", value: "bob", url: base }])],
  ];
  for (const [how, path, what, text, before] of saying) {
    const notice = `the notice of ${how} is drawn by the page that loads in full, once`;
    if (!signsIn || !swaps) {
      skip(notice, signsIn ? noSwaps : cookies);
      continue;
    }
    await tab(notice, path, "ann", async ({ page, press, follow }) => {
      await page.addInitScript(() => document.addEventListener("corten:notice", () => sessionStorage.setItem("told", "1")));
      await before({ page, press, follow });
      const stayed = await kept(page);
      await press(what);
      const [said, loaded] = [await page.textContent("#guest-said"), !(await kept(page))];
      await page.reload();
      const [again, told] = [await page.textContent("#guest-said"), await page.evaluate(() => sessionStorage.getItem("told"))];
      check(notice, stayed && loaded && said === text && again === "" && told === null, JSON.stringify({ stayed, loaded, said, again, told }));
    });
  }

  // A page that reads itself again navigates, for which WebKit drops a full load on its way.
  const pending = "a page that reads itself again waits for the full load a sign-out asked for";
  const crossed = `${pending}, while a script changes the address too`;
  const refused = "a page that stays, as the user kept that load from happening, reads itself again, in Firefox 30 s later";
  const unsaid = "a page that stays, as the user kept that load from happening, asks for it again 30 s later without the Navigation API";
  const ended = ["stopped", "dropped for a download"].map((how) => `a page that reads itself again does so soon after the full load on its way was ${how}`);
  if (!swaps) for (const name of [pending, crossed, refused, ...ended]) skip(name, noSwaps);
  else {
    const path = "/smoke/guest/in/none-again";
    const guest = signsIn ? "ann" : null;
    for (const name of [pending, crossed]) await tab(name, path, guest, async ({ page, line }) => {
      let loads = 0;
      /** @type {(value?: unknown) => void} */
      let send = () => {};
      const held = new Promise((resolve) => (send = resolve));
      await page.route(`**${path}`, async (route) => {
        if (route.request().headers().corten) return route.continue();
        loads += 1;
        await held;
        await route.continue().catch(() => {});
      });
      // Once the load is asked for, a minute passes by the page's clock.
      await page.evaluate((crosses) => addEventListener("beforeunload", () => {
        const later = performance.now() + 60_000;
        performance.now = () => later;
        // As a sort or a tab that puts itself in the address does.
        if (crosses) setTimeout(() => history.replaceState(history.state, "", location.href), 300);
      }), name === crossed);
      await page.click('main button:text-is("none-again")', { noWaitAfter: true });
      for (let n = 0; n < 80 && !loads; n++) await page.waitForTimeout(100);
      // Longer than the second after which the page reads itself again.
      await page.waitForTimeout(2500);
      send();
      const loaded = await page.waitForFunction(() => /** @type {any} */ (window).__marker !== 1 && document.readyState === "complete", null, { timeout: 10_000 }).then(() => true, () => false);
      const after = await line("no one");
      check(name, loaded && loads === 1 && after.endsWith("for no one"), JSON.stringify({ loaded, loads, after }));
    });
    for (const name of ended) await tab(name, path, guest, async ({ page }) => {
      let loads = 0;
      let reads = 0;
      /** @type {(value?: unknown) => void} */
      let send = () => {};
      const held = new Promise((resolve) => (send = resolve));
      await page.route(`**${path}`, async (route) => {
        if (route.request().headers().corten) return (reads += loads), route.continue();
        loads += 1;
        await held;
        await route.abort().catch(() => {});
      });
      await page.evaluate((stops) => addEventListener("beforeunload", () => setTimeout(() => {
        if (stops) return stop();
        const link = Object.assign(document.createElement("a"), { href: "/robots.txt", download: "robots.txt" });
        document.body.append(link);
        link.click();
      }, 500), { once: true }), name === ended[0]);
      await page.click('main button:text-is("none-again")', { noWaitAfter: true });
      for (let n = 0; n < 100 && !reads; n++) await page.waitForTimeout(100);
      check(name, loads > 0 && reads > 0, JSON.stringify({ loads, reads }));
      send();
    });
    await tab(refused, "/smoke/guest/in/none-live", guest, async ({ page }) => {
      await page.clock.install();
      await page.goto(`${base}${path}`);
      let reads = 0;
      page.on("request", (r) => {
        if (new URL(r.url()).pathname === path && r.headers().corten) reads += 1;
      });
      let asked = 0;
      page.on("dialog", (dialog) => ((asked += 1), dialog.dismiss()));
      /** @type {string[]} */
      const thrown = [];
      page.on("pageerror", (error) => thrown.push(String(error)));
      await page.evaluate(() => addEventListener("beforeunload", (event) => event.preventDefault()));
      await page.click('main button:text-is("none-again")');
      for (let n = 0; n < 50 && !asked; n++) await page.waitForTimeout(100);
      // The form's own read of the page it leads to has been.
      reads = 0;
      for (let n = 0; n < 50 && !reads; n++) await page.waitForTimeout(100);
      const soon = reads > 0;
      if (silent) await page.clock.fastForward(30_000);
      for (let n = 0; n < 50 && !reads; n++) await page.waitForTimeout(100);
      const now = { asked, soon, reads, thrown, at: page.url().slice(base.length) };
      check(refused, asked === 1 && soon !== silent && reads > 0 && !thrown.length && now.at === path, JSON.stringify(now));
    });
  }
  await tab(unsaid, "/smoke/guest/in/none-live", signsIn ? "ann" : null, async ({ page }) => {
    await page.addInitScript(() => Object.defineProperty(window, "navigation", { value: undefined }));
    await page.clock.install();
    await page.goto(`${base}/smoke/guest/in/none-again`);
    let asked = 0;
    page.on("dialog", (dialog) => ((asked += 1), dialog.dismiss()));
    await page.evaluate(() => addEventListener("beforeunload", (event) => event.preventDefault()));
    await page.click('main button:text-is("none-again")', { noWaitAfter: true });
    for (let n = 0; n < 50 && !asked; n++) await page.waitForTimeout(100);
    await page.waitForTimeout(2500);
    const soon = asked;
    await page.clock.fastForward(30_000);
    for (let n = 0; n < 50 && asked === soon; n++) await page.waitForTimeout(100);
    check(unsaid, soon === 1 && asked > soon, JSON.stringify({ soon, asked }));
  });

  const error = "a form sent on to a write that refuses it draws the error page in place, at the address of the page it was sent from";
  if (!swaps) skip(error, noSwaps);
  else {
    await withContext(browser, error, async (context) => {
      const page = await openPage(context, error);
      await page.goto(`${base}/smoke/refused`);
      /** @type {string[]} */
      const asked = [];
      page.on("request", (r) => {
        if (new URL(r.url()).pathname === "/smoke/refused") asked.push(r.method());
      });
      await page.evaluate(() => {
        /** @type {any} */ (window).__marker = 1;
        // A stream beside `<main>`, so that a write that may have changed who is asking counts.
        const live = document.createElement("corten-live");
        live.setAttribute("src", "/smoke/guest/line");
        document.body.append(live);
      });
      await page.click("#refused");
      const shown = await page.waitForFunction(() => document.querySelector("main h1")?.textContent === "Something went wrong", null, { timeout: 5000 }).then(() => true, () => false);
      const now = { shown, kept: await kept(page), at: page.url().slice(base.length), asked };
      check(error, shown && now.kept && now.at === "/smoke/refused" && asked.join() === "POST,POST", JSON.stringify(now));
    });
  }

  const quiet = "signing out by a redirect the handler makes itself, in a layout with no stream, draws the page it leads to in the same document";
  if (!signsIn || !swaps) skip(quiet, signsIn ? noSwaps : cookies);
  else {
    await tab(quiet, "/smoke/guest/in/none-still", "ann", async ({ press, same }) => {
      await press("none-still");
      check(quiet, await same());
    });
  }

  for (const method of ["post", "get"]) {
    const nothing = `signing out by a ${method} form answered with nothing (204) closes the last guest's stream at the next page`;
    if (!signsIn) {
      skip(nothing, cookies);
      continue;
    }
    await tab(nothing, "/smoke/guest/in/none-live", "ann", async ({ page, line, press, follow }) => {
      await page.route("**/smoke/guest/write/out-in-place*", async (route) => {
        await page.context().clearCookies();
        await route.fulfill({ status: 204, headers: { "corten-cookies": "changed" } });
      });
      await page.evaluate((method) => {
        for (const form of document.forms) if (form.action.includes("out-in-place")) form.method = method;
      }, method);
      await press("out-in-place");
      const still = await line("ann");
      await follow("/smoke/guest/in/none-live");
      const after = await line("no one");
      check(nothing, still.endsWith("for ann") && after.endsWith("for no one"), JSON.stringify({ still, after }));
    });
  }

  // As a dropped connection leaves it, and a redirect the handler makes itself to another site.
  for (const method of ["post", "get"]) {
    const lost = `a sign-out by a ${method} form whose answer fetch refuses closes the last guest's stream at the next page`;
    if (!signsIn) {
      skip(lost, cookies);
      continue;
    }
    await tab(lost, "/smoke/guest/in/none-live", "ann", async ({ page, line, press, follow }) => {
      await page.route("**/smoke/guest/write/out-in-place*", async (route) => {
        await page.context().clearCookies();
        await route.abort();
      });
      await page.evaluate((method) => {
        for (const form of document.forms) if (form.action.includes("out-in-place")) form.method = method;
      }, method);
      await press("out-in-place");
      const still = await line("ann");
      await follow("/smoke/guest/everyone");
      const after = await line("no one");
      check(lost, still.endsWith("for ann") && after.endsWith("for no one"), JSON.stringify({ still, after }));
    });
  }

  // The link followed before the write's answer was read left it unread: the server did the write by
  // then, or was still at it as it drew the link's page, which so must not be the last word.
  for (const late of [false, true]) {
    const cut = `signing out cut off by a link between pages for everyone${late ? ", which the server draws first," : ""} closes the last guest's stream at the page after`;
    if (!signsIn || !swaps) {
      skip(cut, signsIn ? noSwaps : cookies);
      continue;
    }
    await tab(cut, "/smoke/guest/everyone", "ann", async ({ page, line, follow, same }) => {
      /** @type {() => void} */
      let release = () => {};
      const held = new Promise((resolve) => (release = () => resolve(true)));
      /** @type {() => void} */
      let reached = () => {};
      const done = new Promise((resolve) => (reached = () => resolve(true)));
      await page.route("**/smoke/guest/write/out-to-everyone", async (route) => {
        await route.fetch({ maxRedirects: 0 });
        reached();
        await held;
        await route.abort().catch(() => {});
      });
      await page.click('main button:text-is("out-to-everyone")');
      await driverStep(`${cut}: the write is done`, done);
      // The write done here already changed the cookie: put back, it is one the server has not come to.
      if (late) await page.context().addCookies([{ name: "guest", value: "ann", url: base }]);
      else await page.context().clearCookies();
      for (let n = 0; n < 2; n++) {
        if (late && n) await page.context().clearCookies();
        await follow("/smoke/guest/everyone");
      }
      release();
      const after = await line("no one");
      check(cut, after.endsWith("for no one") && !(await same()), JSON.stringify({ after }));
    });
  }

  // Another write changes a cookie while the page the sign-out leads to is on its way.
  const late = "signing out to a page for everyone, with another cookie changed before it comes, closes the last guest's stream";
  if (!signsIn || !swaps) skip(late, signsIn ? noSwaps : cookies);
  else {
    await tab(late, "/smoke/guest/everyone", "ann", async ({ page, line, same }) => {
      /** @type {() => void} */
      let release = () => {};
      const held = new Promise((resolve) => (release = () => resolve(true)));
      await page.route("**/smoke/guest/everyone", async (route) => {
        await held;
        await route.continue();
      });
      const asked = page.waitForRequest((r) => new URL(r.url()).pathname === "/smoke/guest/everyone", { timeout: 5000 });
      await page.click('main button:text-is("out-to-everyone")');
      await asked;
      await page.click('main button:text-is("theme-in-place")');
      await page.waitForFunction(() => document.querySelector("#guest-said")?.textContent === "Kept in place", null, { timeout: 5000 });
      release();
      await page.waitForFunction(() => document.querySelector("#guest-said")?.textContent === "", null, { timeout: 5000 });
      const after = await line("no one");
      check(late, after.endsWith("for no one") && !(await same()), JSON.stringify({ after }));
    });
  }

  // The last page that named a guest did so before the page for everyone, or since the document came.
  for (const [where, from, write, title] of [
    ["past a page for everyone", "/smoke/guest", "to-everyone", "Everyone"],
    ["in a document that came for everyone", "/smoke/guest/everyone", "save", "Guest"],
  ]) {
    const elsewhere = `a guest who changed in another tab is found by the next write ${where}`;
    if (!signsIn) {
      skip(elsewhere, cookies);
      continue;
    }
    await tab(elsewhere, from, "ann", async ({ page, line, press }) => {
      await press(write);
      const at = await page.title();
      await driverStep(`${elsewhere}: change the guest`, page.context().addCookies([{ name: "guest", value: "bob", url: base }]));
      await press("save");
      const after = await line("bob");
      check(elsewhere, at === title && after.endsWith("for bob"), JSON.stringify({ at, after }));
    });
  }

  const own = "a write's own page drawn for a guest who changed in another tab draws its layout, and the next page closes the last guest's stream";
  if (!swaps || !signsIn) skip(own, swaps ? cookies : noSwaps);
  else {
    await tab(own, "/smoke/guest", "ann", async ({ page, line, press, follow }) => {
      await driverStep(`${own}: change the guest`, page.context().addCookies([{ name: "guest", value: "bob", url: base }]));
      await press("out-with-page");
      const [stays, header] = [await kept(page), await page.textContent("header")];
      await driverStep(`${own}: change the guest again`, page.context().addCookies([{ name: "guest", value: "bob", url: base }]));
      await follow("/smoke/guest");
      const after = await line("bob");
      check(own, stays && header?.trim() === "Guest bob" && after.endsWith("for bob"), JSON.stringify({ stays, header, after }));
    });
  }

  // Drawn or not, the guest the layout read found is another: the header is what the page can show.
  for (const shown of [true, false]) {
    const read = `a page that reads itself again keeps its document and what was typed when the guest changed${shown ? "" : ", which nothing drawn says"}, and the next page closes the last guest's stream`;
    if (!swaps || !signsIn) {
      skip(read, swaps ? cookies : noSwaps);
      continue;
    }
    const path = "/smoke/guest/in/who-again";
    await tab(read, path, "ann", async ({ page, line, press, follow }) => {
      await page.route(`**${path}`, async (route) => {
        const response = await route.fetch({ headers: { ...route.request().headers(), "accept-encoding": "identity" } });
        const body = await response.text();
        await route.fulfill({ response, body: shown ? body : body.replace(/<b>\w+<\/b>/, "") });
      });
      // Reached by a write, so each read is of the whole page.
      await press("save");
      // A read of the page before it may have been drawn first.
      await page.waitForFunction(() => document.querySelector("#guest-said")?.textContent === "Saved", null, { timeout: 10_000 });
      await page.fill("textarea", "a draft");
      // The next read is sent once the last is drawn, and one may be on its way.
      const more = async () => {
        for (let n = 0; n < 3; n++) await page.waitForResponse((r) => new URL(r.url()).pathname === path, { timeout: 5000 });
      };
      await more();
      await driverStep(`${read}: change the guest`, page.context().addCookies([{ name: "guest", value: "bob", url: base }]));
      await more();
      const [stays, header, typed] = [await kept(page), (await page.textContent("header"))?.trim(), await page.inputValue("textarea")];
      await follow(path);
      const after = await line("bob");
      check(read, stays && header === (shown ? "Guest bob" : "Guest") && typed === "a draft" && after.endsWith("for bob"), JSON.stringify({ stays, header, typed, after }));
    });
  }

  const named = "signing out in a layout with no stream that names the guest draws the layout in the same document";
  if (!swaps || !signsIn) skip(named, swaps ? cookies : noSwaps);
  else {
    await tab(named, "/smoke/guest/in/who-still", "ann", async ({ page, press }) => {
      const before = await page.textContent("header");
      await press("out");
      const after = await page.textContent("header");
      check(named, (await kept(page)) && before?.trim() === "Guest ann" && after?.trim() === "Guest", JSON.stringify({ kept: await kept(page), before, after }));
    });
  }

  // A page that reads itself again leaves what a cookie says to the next page: a full load would
  // take the page from under the user.
  for (const how of ["a link", "a write"]) {
    const kept = `a page for everyone that reads itself again, reached by ${how}, stays as it is once a patch kept another cookie`;
    const left = `signing out with a patch on such a page, reached by ${how}, closes the last guest's stream at the next page`;
    if (!swaps || !signsIn) {
      skip(kept, swaps ? cookies : noSwaps);
      skip(left, swaps ? cookies : noSwaps);
      continue;
    }
    /** @param {import("@playwright/test").Page} page @param {(what: string) => Promise<void>} press */
    const arrive = async (page, press) => {
      if (how === "a link") await page.click('main a[href="/smoke/guest/again"]');
      else await press("to-again");
      await page.waitForFunction(() => document.title === "Again", null, { timeout: 5000 });
      // A write's page draws its own header, without the guest's name: the one to keep from here.
      await page.evaluate(() => {
        /** @type {any} */ (document.querySelector("header")).__marker = 1;
      });
    };
    /** @param {import("@playwright/test").Page} page */
    const readAgain = (page) => page.waitForResponse((r) => new URL(r.url()).pathname === "/smoke/guest/again", { timeout: 5000 });
    await tab(kept, "/smoke/guest", "ann", async ({ page, press, same }) => {
      await arrive(page, press);
      await page.fill("textarea", "a draft");
      await press("theme-in-place");
      // The next read is sent once the last is drawn, and one may be on its way.
      for (let n = 0; n < 3; n++) await readAgain(page);
      const [typed, said] = [await page.inputValue("textarea"), await page.textContent("#guest-said")];
      check(kept, (await same()) && typed === "a draft" && said === "Kept in place", JSON.stringify({ same: await same(), typed, said }));
    });
    await tab(left, "/smoke/guest", "ann", async ({ page, line, press, follow, same }) => {
      await arrive(page, press);
      await press("out-in-place");
      // The next read draws what changed on the page, and leaves the sign-out to the next page.
      const said = await line("ann");
      const drawn = `${/\d+/.exec(said)?.[0]} lines`;
      await page.waitForFunction((drawn) => document.querySelector("#guest-lines")?.textContent === drawn, drawn, { timeout: 5000 });
      const kept = await same();
      await follow("/smoke/guest/everyone");
      const after = await line("no one");
      check(left, kept && after.endsWith("for no one"), JSON.stringify({ kept, after }));
    });
  }

  const draft = "what a guest typed does not come back with Back once they signed out";
  if (!signsIn) skip(draft, cookies);
  else {
    await tab(draft, "/smoke/guest", "ann", async ({ page, press, follow }) => {
      await page.fill("textarea", "ann's draft");
      await follow("/smoke/guest/everyone");
      await press("out-to-everyone");
      await drawn(page, () => page.goBack());
      const typed = await page.inputValue("textarea");
      check(draft, typed === "", JSON.stringify(typed));
    });
  }

  // Under a stream a cookie decides whatever the page names: the runtime cannot tell a theme, or the
  // same guest's session with another value, from someone else's.
  for (const [how, what, guest] of /** @type {const} */ ([
    ["keeps another cookie", "theme", "ann"],
    ["keeps another cookie with a patch", "theme-in-place", "ann"],
    ["gives the session a new value", "roll", "ann"],
    ["gives the session a new value with a patch", "roll-in-place", "ann"],
    ["keeps another cookie", "theme", null],
  ])) {
    const who = guest ?? "no one";
    const name = `a write that ${how}, in a layout with a stream, loads the next page in full, for ${who}`;
    if (!signsIn) {
      skip(name, cookies);
      continue;
    }
    await tab(name, "/smoke/guest", guest, async ({ line, press, follow, streams, same }) => {
      const before = streams();
      await press(what);
      if (what.endsWith("-in-place")) await follow("/smoke/guest");
      const after = await line(who);
      check(name, !(await same()) && streams() === before + 1 && after.endsWith(`for ${who}`), JSON.stringify({ before, streams: streams(), after }));
    });
  }

  // No cookie changed (a notice's does not count), or the layout holds no stream, so nothing of
  // anyone's to close: by a redirect, and by a patch before a link.
  /** @type {[string, string, string | null, string][]} */
  const same = [
    ["leaves a notice", "save", "ann", "/smoke/guest"],
    ["leaves a notice", "save", null, "/smoke/guest"],
    ["keeps a first cookie in a layout with no stream", "theme", null, "/smoke/guest/in/who-still"],
  ];
  for (const around of ["none-still", "banner-still", "who-still", "none-inside"]) {
    for (const what of ["theme", "theme-in-place", "roll", "roll-in-place", "out"]) {
      // Signing out draws the header anew where it names the guest (above).
      if (what === "out" && around === "who-still") continue;
      same.push([`changes a cookie (${what}) in a layout with no stream of its own (${around})`, what, "ann", `/smoke/guest/in/${around}`]);
    }
  }
  for (const [how, what, guest, path] of same) {
    const who = guest ?? "no one";
    const name = `a write that ${how} leaves the document, its layout and its stream as they are, for ${who}`;
    if (!swaps || !signsIn) {
      skip(name, swaps ? cookies : noSwaps);
      continue;
    }
    await tab(name, path, guest, async ({ page, line, press, follow, streams, same }) => {
      const held = !unstreamed(path);
      const before = streams();
      await press(what);
      const said = (await page.textContent("#guest-said")) ?? "";
      /** @type {(string | undefined)[]} */
      const asked = [];
      page.on("request", (r) => {
        if (new URL(r.url()).pathname === path) asked.push(r.headers().corten);
      });
      await follow(path);
      const after = held ? await line(who) : "";
      check(
        name,
        // The link after it asks for `<main>` alone: nothing is left to read whole.
        (await same()) && (!held || (streams() === before && after.endsWith(`for ${who}`))) && (what !== "save" || said === "Saved") && asked.length > 0 && asked.every((mode) => mode === "nav"),
        JSON.stringify({ same: await same(), before, streams: streams(), after, said, asked }),
      );
    });
  }
}
