import { base, skip, check, deliverFixture, driverStep, holdReply, precommits, reportChecksAfter, settleReply, watchRoute, withCleanup, withPage, withRoutes } from "./helpers.mjs";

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

/** A story's link on News: its headline's (`h3`) or its sector's (`p`). @param {number} n @param {"h3" | "p"} part */
const story = (n, part) => `#stories > li:nth-child(${n}) ${part} a`;
// Each page drawn and settled: back or forward has ended, with what it did to focus.
const onNews = () => location.pathname === "/news" && !location.search && !navigation.transition && !document.querySelector("main[aria-busy]") && !!document.querySelector("#stories");
const onSector = () => location.pathname === "/news" && location.search.startsWith("?sector=") && !location.hash && !navigation.transition && !document.querySelector("main[aria-busy]");
const onAlerts = () => location.pathname === "/alerts" && !navigation.transition && !document.querySelector("main[aria-busy]");
const onPlace = () => location.hash === "#briefing" && new URLSearchParams(location.search).has("r") && !navigation.transition && !document.querySelector("main[aria-busy]");

const staticPage = (title, heading, image = "") => `<!doctype html><title>${title}</title><main><h1>${heading}</h1>${image}</main>`;

/** @param {import("@playwright/test").Page} page @param {string} name @param {string} what @param {() => boolean} test */
const reach = (page, name, what, test) => driverStep(`${name}: wait for ${what}`, page.waitForFunction(test));

/** Where focus is, read without moving it, and where the page is scrolled.
 * @param {import("@playwright/test").Page} page @param {string} name @param {string} selector */
const focusIn = (page, name, selector, what = "read focus and scroll") => driverStep(`${name}: ${what}`, page.evaluate((selector) => ({
  on: document.activeElement === document.querySelector(selector),
  body: document.activeElement === document.body,
  href: /** @type {HTMLAnchorElement | null} */ (document.querySelector(selector))?.href,
  y: scrollY,
}), selector));

// Where a story list's first Tab stop starts: its heading, clicked. After a swap, WebKit's Tab goes
// on from where the old `<main>` was, not from the start of the page.
const stories = "section[aria-labelledby] > h2";

/**
 * Reaches the link with Tab, scrolls away from it and follows it with Enter, as a keyboard user
 * does: as the first Tab stop (the server draws the page without that again), or, with `from`,
 * the first one after that element, clicked. Returns the address it had and the scroll position it
 * was followed from.
 * @param {import("@playwright/test").Page} page @param {string} name @param {string} selector
 * @param {{ href?: string, from?: string, scroll?: number | "bottom" }} [how]
 */
async function follow(page, name, selector, { href, from, scroll = 100 } = {}) {
  const to = await driverStep(`${name}: prepare the link`, page.$eval(selector, (el, [href, first]) => {
    const link = /** @type {HTMLAnchorElement} */ (el);
    if (first) link.tabIndex = 1;
    if (href) link.href = href;
    return link.href;
  }, /** @type {[string | undefined, boolean]} */ ([href, !from])));
  if (from) await driverStep(`${name}: click before the link`, page.click(from));
  await driverStep(`${name}: Tab to the link`, page.keyboard.press("Tab"));
  const before = await driverStep(`${name}: scroll away from the focused link`, page.evaluate(([selector, scroll]) => {
    if (document.activeElement !== document.querySelector(selector)) throw Error("Tab missed the link");
    scrollTo(0, scroll === "bottom" ? document.scrollingElement?.scrollHeight ?? 0 : scroll);
    return scrollY;
  }, [selector, scroll]));
  await driverStep(`${name}: follow the link`, page.keyboard.press("Enter"));
  return { to, before };
}

/**
 * Follows News's second story's link by a full document load, then goes back to News, which the
 * browser loads in a new document: `early`, before News's own `load` (an image is on its way),
 * else by a `data-reload` link. `first` runs in the new News before its markup is parsed. With
 * `refused`, the link is answered 204, which leaves News on screen, and a script goes there
 * instead. Returns where focus and the scroll were and are, and whether each load was of the kind
 * the case is for.
 * @param {import("@playwright/test").Page} page @param {string} name
 * @param {{ early: boolean, first?: () => void, refused?: boolean }} how
 */
function throughFullLoad(page, name, { early, first, refused }) {
  const image = holdReply(page);
  return withRoutes(page, name, async (routes) => {
    if (early) {
      await routes.install((url) => url.pathname === "/smoke-slow.png", async (route) => {
        await image.promise;
        await settleReply(`${name}: answer the image`, route.fulfill({ status: 204 }));
      });
      await driverStep(`${name}: give the next News a slow image`, page.addInitScript(() => addEventListener("DOMContentLoaded", () => {
        if (sessionStorage.getItem("smoke-slow")) return;
        sessionStorage.setItem("smoke-slow", "1");
        document.body.append(Object.assign(new Image(), { src: "/smoke-slow.png" }));
      })));
      await driverStep(`${name}: open News with the image pending`, page.goto(`${base}/news`, { waitUntil: "domcontentloaded" }));
    } else await driverStep(`${name}: mark the link data-reload`, page.$eval(story(2, "p"), (el) => el.setAttribute("data-reload", "")));
    const state = await driverStep(`${name}: mark this document`, page.evaluate(() => {
      /** @type {any} */ (window).smokeOld = true;
      return document.readyState;
    }));
    const answered = Promise.withResolvers();
    let nth = 0;
    if (refused) await routes.install((url) => url.pathname === "/news" && !!url.search, (route) => (nth++
      ? driverStep(`${name}: forward the script's navigation`, route.fallback())
      : settleReply(`${name}: answer the link 204`, route.fulfill({ status: 204 }).then(() => answered.resolve(undefined)))));
    const { to, before } = await follow(page, name, story(2, "p"));
    if (refused) {
      await driverStep(`${name}: wait for the 204`, answered.promise);
      await driverStep(`${name}: go there from a script`, page.evaluate((to) => void setTimeout(() => location.assign(to)), to));
    }
    await reach(page, name, "the sector's page", onSector);
    image.release();
    if (first) await driverStep(`${name}: run the page's own code first`, page.addInitScript(first));
    await driverStep(`${name}: go back`, page.goBack());
    await reach(page, name, "News", onNews);
    // The runtime focuses the link once the page's modules are in, a moment after News is there.
    await driverStep(`${name}: let something take focus`, page.evaluate(() => new Promise((done) => {
      const until = performance.now() + 2000;
      const look = () => (document.activeElement !== document.body || performance.now() > until ? setTimeout(done, 50) : setTimeout(look, 20));
      look();
    })));
    const now = await driverStep(`${name}: read the document`, page.evaluate(() => ({
      fresh: !(/** @type {any} */ (window).smokeOld),
      kept: sessionStorage.getItem("corten-followed"),
    })));
    return { to, before, back: await focusIn(page, name, story(2, "p")), now, full: now.fresh && state === (early ? "interactive" : "complete") };
  }, image.release);
}

/**
 * The server's answer to a link it sends to another address (`corten-location`), for the runtime's
 * read alone: `fragment`, the sector's page at its briefing; else Alerts.
 * @param {Parameters<Parameters<typeof withRoutes>[2]>[0]} routes @param {string} name @param {boolean} fragment
 */
const sendOn = (routes, name, fragment) => routes.install(
  (url) => (fragment ? url.pathname === "/news" && url.searchParams.has("sector") && !url.searchParams.has("r") : url.pathname.endsWith("/read")),
  (route) => {
    const url = new URL(route.request().url());
    return route.request().headers().corten
      ? deliverFixture(`${name}: answer with another address`, route, { status: 204, headers: { "corten-location": fragment ? `${url.pathname}${url.search}&r=1#briefing` : "/alerts" } })
      : driverStep(`${name}: pass the request on`, route.fallback());
  },
);

/**
 * Holds the first read of News the runtime makes (back to it), until `wait` is released.
 * @param {Parameters<Parameters<typeof withRoutes>[2]>[0]} routes @param {string} name @param {ReturnType<typeof holdReply>} wait
 */
function holdNews(routes, name, wait) {
  let held = 0;
  return routes.install((url) => url.pathname === "/news" && !url.search, async (route) => {
    if (!route.request().headers().corten || held++) return driverStep(`${name}: pass the request on`, route.fallback());
    await wait.promise;
    await settleReply(`${name}: answer the held read`, route.fallback());
  });
}

/** @type {Array<[string, (page: import("@playwright/test").Page, name: string) => Promise<void>]>} */
/**
 * Makes News a page whose second story's sector link is a nav link (\`data-nav\`) at the far end of
 * a row wider than its list, so drawing News again (Back) marks the link current and the runtime
 * scrolls the list sideways to bring it into view. \`window.smokeView()\` then reads that link.
 * @param {import("@playwright/test").Page} page @param {string} name
 * @param {Parameters<Parameters<typeof withRoutes>[2]>[0]} routes
 */
async function overflowingResults(page, name, routes) {
  await routes.install((url) => url.pathname === "/news" && !url.search, async (route) => {
    if (!route.request().headers().corten) return route.fallback();
    const response = await route.fetch({ headers: { ...route.request().headers(), "accept-encoding": "identity" } });
    const headers = { ...response.headers() };
    delete headers["content-encoding"];
    delete headers["content-length"];
    const body = await response.text();
    await route.fulfill({
      status: response.status(),
      headers,
      body: body.replaceAll(' aria-current="page"', "").replaceAll(' href="/news?sector=', ' data-nav href="/news?sector='),
    });
  });
  await routes.install((url) => url.pathname === "/smoke-traversal.css", (route) => route.fulfill({
    contentType: "text/css",
    body: "#stories { width: 12rem !important; overflow-x: auto !important; } #stories > li { min-width: 50rem !important; } #stories > li p:last-child a { margin-left: 40rem !important; }",
  }));
  await driverStep(`${name}: install an overflowing result row`, page.evaluate(() => {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = "/smoke-traversal.css";
    document.head.append(link);
    /** @type {any} */ (window).smokeView = () => {
      const link = document.querySelector("#stories > li:nth-child(2) p a");
      const list = document.querySelector("#stories");
      if (!link || !list) return null;
      const [at, box] = [link.getBoundingClientRect(), list.getBoundingClientRect()];
      return { focused: document.activeElement === link, inView: at.left >= box.left && at.right <= box.right,
        left: at.left, right: at.right, scroll: list.scrollLeft, current: link.getAttribute("aria-current") };
    };
  }));
  await driverStep(`${name}: wait for the overflowing result row`, page.waitForFunction(() =>
    Array.from(document.styleSheets).some((sheet) => sheet.href?.endsWith("/smoke-traversal.css"))));
}

/**
 * Holds the page's animation frames until \`smokeFrames.run()\` runs them, and records how the next
 * back or forward ends (\`smokeEnded\`: "finished" or its error's name, with the link as it was
 * then). The list on screen is marked, so its replacement shows News drawn again.
 * @param {import("@playwright/test").Page} page @param {string} name
 */
const holdFrames = (page, name) => driverStep(`${name}: hold animation frames`, page.evaluate(() => {
  const w = /** @type {any} */ (window);
  document.querySelector("#stories")?.setAttribute("data-smoke-left", "");
  const [request, cancel] = [requestAnimationFrame, cancelAnimationFrame];
  /** @type {(FrameRequestCallback | null)[]} */
  const held = [];
  w.requestAnimationFrame = (/** @type {FrameRequestCallback} */ run) => held.push(run);
  w.cancelAnimationFrame = (/** @type {number} */ id) => void (held[id - 1] = null);
  w.smokeFrames = {
    held: () => held.some(Boolean),
    // The frames held, then two of the browser's own, and the link as it is after them.
    run: () => new Promise((done) => {
      w.requestAnimationFrame = request;
      w.cancelAnimationFrame = cancel;
      for (const run of held.splice(0)) run?.(performance.now());
      request(() => request(() => done({ view: w.smokeView(), ended: w.smokeEnded })));
    }),
  };
  navigation.addEventListener("currententrychange", (event) => {
    if (event.navigationType !== "traverse") return;
    navigation.transition?.finished.then(
      () => (w.smokeEnded = { how: "finished", view: w.smokeView() }),
      (/** @type {Error} */ error) => (w.smokeEnded = { how: error.name, view: w.smokeView() }));
  }, { once: true });
}));

// News drawn again by Back with its link marked current, and its frame not yet run.
const drawnAgain = () => !!document.querySelector("#stories:not([data-smoke-left])") &&
  document.querySelector("#stories > li:nth-child(2) p a")?.getAttribute("aria-current") === "page";

/** @type {Array<[string, (page: import("@playwright/test").Page, name: string) => Promise<void>]>} */
const backToLinkCases = [
  ["Back draws a same-origin page without the Corten runtime", async (page, name) => {
    await withRoutes(page, name, async (routes) => {
      await routes.install((url) => url.pathname === "/smoke-no-runtime", (route) => route.fulfill({
        status: 200,
        contentType: "text/html",
        body: staticPage("No runtime", "No runtime"),
      }));
      await driverStep(`${name}: add the static link`, page.evaluate(() => {
        const link = document.createElement("a");
        link.href = "/smoke-no-runtime";
        link.textContent = "No runtime";
        document.querySelector("main")?.prepend(link);
        link.focus();
        link.click();
      }));
      await reach(page, name, "the page without the runtime", () => location.pathname === "/smoke-no-runtime" && document.title === "No runtime");
      await driverStep(`${name}: go back`, page.goBack());
      await reach(page, name, "News after Back", onNews);
      const current = await page.evaluate(() => ({ path: location.pathname, title: document.title }));
      check(name, current.title.startsWith("News"), JSON.stringify(current));
    });
  }],
  ["Back before load from another shell draws the earlier page", async (page, name) => {
    const image = holdReply(page);
    await withRoutes(page, name, async (routes) => {
      await routes.install((url) => url.pathname === "/smoke-other-shell", (route) => route.fulfill({
        status: 200,
        headers: { "content-type": "text/html", "corten-shell": "other-shell" },
        body: staticPage("Other shell", "Other shell", '<img src="/smoke-other-shell.png">'),
      }));
      await routes.install((url) => url.pathname === "/smoke-other-shell.png", async (route) => {
        await image.promise;
        await settleReply(`${name}: release the shell image`, route.fulfill({ status: 204 }));
      });
      const imageRequest = page.waitForRequest("**/smoke-other-shell.png");
      await driverStep(`${name}: add the other-shell link`, page.evaluate(() => {
        const link = document.createElement("a");
        link.href = "/smoke-other-shell";
        link.textContent = "Other shell";
        document.querySelector("main")?.prepend(link);
        link.focus();
        link.click();
      }));
      await driverStep(`${name}: hold the other-shell image`, imageRequest);
      await reach(page, name, "the other shell", () => location.pathname === "/smoke-other-shell" && document.title === "Other shell");
      await driverStep(`${name}: go back before the other shell loads`, page.goBack());
      await reach(page, name, "News after the early Back", onNews);
    }, image.release);
  }],
  ["Back before load after a reload of a swapped page draws the earlier page", async (page, name) => {
    const image = holdReply(page);
    let hold = false;
    let documentLoads = 0;
    await withRoutes(page, name, async (routes) => {
      const runtime = await page.evaluate(() => Array.from(document.scripts, (script) => script.src).find((src) => src.endsWith("/corten.js")));
      await routes.install((url) => url.pathname === "/news" && url.searchParams.has("sector"), async (route) => {
        documentLoads++;
        const nav = !!route.request().headers().corten;
        const body = `<!doctype html><html><head><title>Energy</title><meta name="corten-shell" content="fixture"><script type="module" src="${runtime}"></script></head><body><main><h1>Energy</h1><img src="/smoke-slow-swap-${documentLoads}.png"></main></body></html>`;
        await route.fulfill({ status: 200, headers: nav ? { "content-type": "text/html", "corten-page": "1" } : { "content-type": "text/html" }, body });
      });
      await routes.install((url) => url.pathname.startsWith("/smoke-slow-swap-"), async (route) => {
        const response = { status: 200, contentType: "image/png", headers: { "cache-control": "no-store" }, body: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=", "base64") };
        if (!hold) return route.fulfill(response);
        await image.promise;
        await settleReply(`${name}: release the reloaded page image`, route.fulfill(response));
      });
      const imageRequest = page.waitForRequest("**/smoke-slow-swap-1.png");
      await driverStep(`${name}: add the swapped link`, page.evaluate(() => {
        const link = document.createElement("a");
        link.href = "/news?sector=energy";
        link.textContent = "Slow swap";
        link.id = "smoke-slow-swap";
        document.querySelector("main")?.prepend(link);
        link.focus();
        link.click();
      }));
      await driverStep(`${name}: wait for the swapped image`, imageRequest);
      await reach(page, name, "the swapped page", () => location.search === "?sector=energy" && document.title === "Energy" && !!document.querySelector('img[src="/smoke-slow-swap-1.png"]'));
      hold = true;
      const reloadedImage = page.waitForRequest("**/smoke-slow-swap-2.png");
      await driverStep(`${name}: reload the swapped page`, page.reload({ waitUntil: "domcontentloaded" }));
      await driverStep(`${name}: hold the reloaded page image`, reloadedImage);
      await driverStep(`${name}: go back before the reloaded page loads`, page.goBack());
      await reach(page, name, "News after the reloaded page's Back", onNews);
    }, image.release);
  }],
  ["Handlers runtime reloads an earlier document entry but not its own push entry", async (page, name) => {
    await withRoutes(page, name, async (routes) => {
      const handlers = await driverStep(`${name}: find the handlers runtime`, page.evaluate(() => {
        const whole = Array.from(document.scripts, (script) => script.src).find((src) => src.endsWith("/corten.js"));
        if (!whole) throw Error("the whole runtime script was not found");
        return whole.replace(/corten\.js$/, "handlers.js");
      }));
      await routes.install((url) => url.pathname === "/smoke-handlers-history", (route) => {
        const nav = !!route.request().headers().corten;
        return route.fulfill({
          status: 200,
          headers: nav ? { "content-type": "text/html", "corten-page": "1" } : { "content-type": "text/html" },
          body: `<!doctype html><html><head><title>Handlers history</title><script type="module" src="${handlers}"></script></head><body><main><h1>Handlers history</h1></main></body></html>`,
        });
      });
      await driverStep(`${name}: add the handlers link`, page.evaluate(() => {
        const link = document.createElement("a");
        link.href = "/smoke-handlers-history";
        link.textContent = "Handlers history";
        document.querySelector("main")?.prepend(link);
        link.click();
      }));
      await reach(page, name, "the swapped handlers page", () => location.pathname === "/smoke-handlers-history" && document.title === "Handlers history");
      await driverStep(`${name}: reload into the handlers runtime`, page.reload({ waitUntil: "domcontentloaded" }));
      await driverStep(`${name}: make a same-document entry`, page.evaluate(() => {
        globalThis.smokeHandlersDocument = document;
        history.pushState({}, "", "/smoke-handlers-history?own");
      }));
      await driverStep(`${name}: go back to the handlers document's own entry`, page.goBack());
      await reach(page, name, "the handlers page's own entry", () => location.pathname === "/smoke-handlers-history" && document.title === "Handlers history");
      await driverStep(`${name}: go forward to the entry the document made`, page.goForward());
      await reach(page, name, "the entry the handlers page made", () => location.search === "?own");
      await driverStep(`${name}: go back again`, page.goBack());
      await reach(page, name, "the handlers page's first entry again", () => location.pathname === "/smoke-handlers-history" && !location.search);
      const same = await driverStep(`${name}: confirm the handlers document stayed`, page.evaluate(() => globalThis.smokeHandlersDocument === document));
      await driverStep(`${name}: go back to the earlier document entry`, page.goBack());
      await reach(page, name, "News after the handlers Back", onNews);
      const title = await page.title();
      check(name, same && title.startsWith("News"), JSON.stringify({ same, title }));
    });
  }],
  ["navigation.transition.finished includes final traversal geometry", async (page, name) => {
    await withRoutes(page, name, async (routes) => {
      await overflowingResults(page, name, routes);
      await driverStep(`${name}: install the app's traversal observer`, page.evaluate(() => {
        const w = /** @type {any} */ (window);
        navigation.addEventListener("currententrychange", (event) => {
          if (event.navigationType !== "traverse") return;
          navigation.transition?.finished.then(() => {
            const finished = w.smokeView();
            requestAnimationFrame(() => requestAnimationFrame(() => (w.traverseGeometry = { finished, after: w.smokeView() })));
          });
        });
      }));
      const { to, before } = await follow(page, name, story(2, "p"), { scroll: "bottom" });
      await reach(page, name, "the sector's page", onSector);
      await driverStep(`${name}: go back`, page.goBack());
      await reach(page, name, "News", onNews);
      await driverStep(`${name}: wait for the app's settled geometry`, page.waitForFunction(() => /** @type {any} */ (window).traverseGeometry));
      const geometry = await driverStep(`${name}: read the app's settled geometry`, page.evaluate(() => /** @type {any} */ (window).traverseGeometry));
      const { finished, after } = geometry ?? {};
      check(name, before > 0 && finished?.focused && finished.inView && after?.focused &&
        finished.left === after.left && finished.right === after.right && finished.scroll === after.scroll,
      JSON.stringify({ before, to, geometry }));
    });
  }],
  // A newer navigation (here a fragment's) takes Back's place after News is drawn and before the
  // frame that brings its current link into view: that frame moves nothing, and nothing is focused.
  ["Back left after its draw moves nothing in the next frame", async (page, name) => {
    await withRoutes(page, name, async (routes) => {
      await overflowingResults(page, name, routes);
      await follow(page, name, story(2, "p"), { scroll: "bottom" });
      await reach(page, name, "the sector's page", onSector);
      await holdFrames(page, name);
      await driverStep(`${name}: go back`, page.evaluate(() => history.back()));
      await driverStep(`${name}: wait for News drawn again`, page.waitForFunction(drawnAgain, null, { polling: 50 }));
      await driverStep(`${name}: navigate to a fragment before the frame`, page.evaluate(() => { location.hash = "smoke-elsewhere"; }));
      const after = await driverStep(`${name}: run the held frame`, page.evaluate(() => /** @type {any} */ (window).smokeFrames.run()));
      const { view, ended } = after ?? {};
      check(name, ended?.how === "AbortError" && view?.scroll === 0 && !view.inView && !view.focused, JSON.stringify(after));
    });
  }],
  // A hidden tab gets no animation frame, whether it was hidden when the page was drawn or is
  // hidden while Back waits for one: Back still ends, with the link in view and focused.
  ...[false, true].map((later) => /** @type {(typeof backToLinkCases)[number]} */ ([
    later ? "Back ends without a frame once its tab is hidden" : "Back in a hidden tab ends without a frame",
    async (page, name) => {
      await withRoutes(page, name, async (routes) => {
        await overflowingResults(page, name, routes);
        await follow(page, name, story(2, "p"), { scroll: "bottom" });
        await reach(page, name, "the sector's page", onSector);
        await holdFrames(page, name);
        // Hidden as the page sees it; the browser still runs the frames, which are held instead.
        const hide = () => void Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
        if (!later) await driverStep(`${name}: hide the tab`, page.evaluate(hide));
        await driverStep(`${name}: go back`, page.evaluate(() => history.back()));
        if (later) {
          await driverStep(`${name}: wait for News drawn again`, page.waitForFunction(drawnAgain, null, { polling: 50 }));
          await driverStep(`${name}: hide the tab`, page.evaluate(() => {
            Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
            document.dispatchEvent(new Event("visibilitychange"));
          }));
        }
        // A Back that never ends is this case's failure, not a stalled step.
        await driverStep(`${name}: wait for Back to end`, page.waitForFunction(() => /** @type {any} */ (window).smokeEnded, null, { polling: 50, timeout: 3000 }).then(() => true, () => false));
        const ended = await driverStep(`${name}: read how Back ended`, page.evaluate(() => /** @type {any} */ (window).smokeEnded));
        check(name, ended?.how === "finished" && ended.view?.inView && ended.view.focused && ended.view.scroll > 0, JSON.stringify(ended));
      });
    },
  ])),
  ["Back restores focus and scroll, and Tab goes on to the next story", async (page, name) => {
    const link = story(2, "p");
    const { to, before } = await follow(page, name, link);
    await reach(page, name, "the sector's page", onSector);
    await driverStep(`${name}: go back`, page.goBack());
    await reach(page, name, "News", onNews);
    const back = await focusIn(page, name, link);
    await driverStep(`${name}: Tab after Back`, page.keyboard.press("Tab"));
    const next = await focusIn(page, name, story(3, "h3"), "read the next Tab stop");
    check(name, back.href === to && back.on && before > 0 && back.y === before && next.on, JSON.stringify({ before, back, next }));
  }],
  // The link the server draws in that place now goes elsewhere: another item, not the one followed.
  ["Back does not focus another link in the same place", async (page, name) => {
    const link = story(2, "p");
    const { to } = await follow(page, name, link, { href: "/alerts" });
    await reach(page, name, "Alerts", onAlerts);
    await driverStep(`${name}: go back`, page.goBack());
    await reach(page, name, "News", onNews);
    const back = await focusIn(page, name, link);
    check(name, back.href !== to && back.body, JSON.stringify(back));
  }],
  // Where the address waits for the answer, the server's `corten-location` is followed by the
  // runtime's own navigation in the link's place, which has no source element of its own.
  ...[false, true].map((fragment) => /** @type {(typeof backToLinkCases)[number]} */ ([
    fragment ? "Back after a redirect to a place on a page restores focus to the link" : "Back after a redirect restores focus to the link",
    async (page, name) => {
      const link = story(2, fragment ? "p" : "h3");
      await withRoutes(page, name, async (routes) => {
        await sendOn(routes, name, fragment);
        const { to } = await follow(page, name, link);
        await reach(page, name, "where the server sent it", fragment ? onPlace : onAlerts);
        await driverStep(`${name}: go back`, page.goBack());
        await reach(page, name, "News", onNews);
        const back = await focusIn(page, name, link);
        await driverStep(`${name}: Tab after Back`, page.keyboard.press("Tab"));
        const next = await focusIn(page, name, fragment ? story(3, "h3") : story(2, "p"), "read the next Tab stop");
        check(name, back.href === to && back.on && next.on, JSON.stringify({ back, next }));
      });
    },
  ])),
  // Back two pages, then forward to the one between: its link, kept, as Back keeps one.
  ["Forward restores focus to the link followed from that page", async (page, name) => {
    const [first, second] = [story(2, "p"), story(1, "h3")];
    await withRoutes(page, name, async (routes) => {
      await sendOn(routes, name, false);
      await follow(page, name, first);
      await reach(page, name, "the sector's page", onSector);
      const { to } = await follow(page, name, second, { from: stories });
      await reach(page, name, "Alerts", onAlerts);
      await driverStep(`${name}: go back two pages`, page.evaluate(() => history.go(-2)));
      await reach(page, name, "News", onNews);
      const back = await focusIn(page, name, first, "read focus on News");
      await driverStep(`${name}: go forward`, page.goForward());
      await reach(page, name, "the sector's page", onSector);
      const ahead = await focusIn(page, name, second, "read focus on the sector's page");
      await driverStep(`${name}: Tab after Forward`, page.keyboard.press("Tab"));
      const next = await focusIn(page, name, story(1, "p"), "read the next Tab stop");
      check(name, back.on && ahead.href === to && ahead.on && next.on, JSON.stringify({ back, ahead, next }));
    });
  }],
  // Back, Tab on, forward and back again: the link was used once, so focus stays with the page.
  ["Back restores the followed link once", async (page, name) => {
    const link = story(2, "p");
    await follow(page, name, link);
    await reach(page, name, "the sector's page", onSector);
    await driverStep(`${name}: go back`, page.goBack());
    await reach(page, name, "News", onNews);
    const first = await focusIn(page, name, link, "read focus after the first Back");
    await driverStep(`${name}: Tab away from the link`, page.keyboard.press("Tab"));
    await driverStep(`${name}: go forward`, page.goForward());
    await reach(page, name, "the sector's page", onSector);
    await driverStep(`${name}: go back again`, page.goBack());
    await reach(page, name, "News", onNews);
    const again = await focusIn(page, name, link, "read focus after the second Back");
    check(name, first.on && !again.on && again.body, JSON.stringify({ first, again }));
  }],
  // While News is on its way back, the user tabs to a link on the page still shown, which the swap
  // then removes: focus is left with the page, not moved to the link followed.
  ["Back does not move focus the user moved while the page came back", async (page, name) => {
    const [link, mine] = [story(2, "p"), story(1, "h3")];
    const wait = holdReply(page);
    await withRoutes(page, name, async (routes) => {
      await holdNews(routes, name, wait);
      await follow(page, name, link);
      await reach(page, name, "the sector's page", onSector);
      await driverStep(`${name}: click before the sector page's first story`, page.click(stories));
      await driverStep(`${name}: go back`, page.goBack());
      await reach(page, name, "News on its way", () => location.pathname === "/news" && !location.search && !!document.querySelector("main[aria-busy]"));
      await driverStep(`${name}: Tab while News is on its way`, page.keyboard.press("Tab"));
      const moved = await focusIn(page, name, mine, "read the focus the user moved");
      wait.release();
      await reach(page, name, "News", onNews);
      const back = await focusIn(page, name, link);
      check(name, moved.on && !back.on && back.body, JSON.stringify({ moved, back }));
    }, wait.release);
  }],
  // Back left for Forward before News came: the link is not used up, and the next Back restores it.
  ["Back left for another traversal keeps the link for the next Back", async (page, name) => {
    const link = story(2, "p");
    const wait = holdReply(page);
    await withRoutes(page, name, async (routes) => {
      await holdNews(routes, name, wait);
      const { to } = await follow(page, name, link);
      await reach(page, name, "the sector's page", onSector);
      await driverStep(`${name}: go back`, page.goBack());
      await reach(page, name, "News on its way", () => location.pathname === "/news" && !location.search && !!document.querySelector("main[aria-busy]"));
      await driverStep(`${name}: go forward before News comes`, page.goForward());
      await reach(page, name, "the sector's page", onSector);
      const ahead = await focusIn(page, name, link, "read focus on the sector's page");
      wait.release();
      await driverStep(`${name}: go back again`, page.goBack());
      await reach(page, name, "News", onNews);
      const back = await focusIn(page, name, link);
      await driverStep(`${name}: Tab after Back`, page.keyboard.press("Tab"));
      const next = await focusIn(page, name, story(3, "h3"), "read the next Tab stop");
      check(name, ahead.body && back.href === to && back.on && next.on, JSON.stringify({ ahead, back, next }));
    }, wait.release);
  }],
  // A link given up before its address changed (Back while its page was on its way) was never
  // followed: forward to that page does not focus it.
  ["Forward does not focus a link left before its address changed", async (page, name) => {
    if (!(await driverStep(`${name}: read whether the address waits for the answer`, page.evaluate(precommits)))) {
      return skip(name, "no precommitHandler: the address changes at the click, so the link is followed at once");
    }
    const [first, second] = [story(2, "p"), story(1, "h3")];
    const wait = holdReply(page);
    await withRoutes(page, name, async (routes) => {
      await routes.install((url) => url.pathname.endsWith("/read"), async (route) => {
        if (!route.request().headers().corten) return driverStep(`${name}: pass the request on`, route.fallback());
        await wait.promise;
        await settleReply(`${name}: drop the held story`, route.abort());
      });
      await follow(page, name, first);
      await reach(page, name, "the sector's page", onSector);
      await follow(page, name, second, { from: stories });
      await reach(page, name, "the story on its way", () => location.search.startsWith("?sector=") && !!document.querySelector("main[aria-busy]"));
      await driverStep(`${name}: go back before the story's address`, page.goBack());
      await reach(page, name, "News", onNews);
      const back = await focusIn(page, name, first, "read focus on News");
      await driverStep(`${name}: go forward`, page.goForward());
      await reach(page, name, "the sector's page", onSector);
      const ahead = await focusIn(page, name, second, "read focus on the sector's page");
      check(name, back.on && !ahead.on && ahead.body, JSON.stringify({ back, ahead }));
    }, wait.release);
  }],
  // A link followed before the page's `load` is the browser's own full load, and so is the way back:
  // the link outlives the document it was in (#3613).
  .../** @type {[string, boolean][]} */ ([["followed before the page loaded", true], ["marked data-reload", false]]).map(([what, early]) => /** @type {(typeof backToLinkCases)[number]} */ ([
    `Back to a page loaded in full again focuses its link ${what}, once`,
    async (page, name) => {
      const { to, before, back, now, full } = await throughFullLoad(page, name, { early });
      check(name, full && back.on && back.href === to && back.y === before && now.kept === "[]", JSON.stringify({ to, before, back, now, full }));
    },
  ])),
  ["Back to a page loaded in full again focuses no link the page was not left by", async (page, name) => {
    const { back, now, full } = await throughFullLoad(page, name, { early: true, refused: true });
    check(name, full && back.body && now.kept === "[]", JSON.stringify({ back, now, full }));
  }],
  ["Back to a page loaded in full again leaves a focus of the page's own", async (page, name) => {
    const { back, now, full } = await throughFullLoad(page, name, {
      early: true,
      first: () => addEventListener("DOMContentLoaded", () => /** @type {HTMLElement | null} */ (document.querySelector("header nav a"))?.focus()),
    });
    check(name, full && !back.on && !back.body && now.kept === "[]", JSON.stringify({ back, now, full }));
  }],
];

/**
 * Back or forward to a page left by a focused link in `<main>` puts focus back on that link, as the
 * browser does for a page it loaded, once, and only when it is the same link in the same place
 * and nothing else took focus meanwhile (#3408).
 * @param {boolean} swaps @param {import("@playwright/test").Browser} browser @param {string} noSwaps
 */
export async function backToLink(swaps, browser, noSwaps) {
  for (const [name, run] of backToLinkCases) {
    if (!swaps) {
      skip(name, noSwaps);
      continue;
    }
    await withPage(browser, name, async (page) => {
      await driverStep(`${name}: open News`, page.goto(`${base}/news`));
      await run(page, name);
    });
  }
}

/**
 * Back and forward go to where each page was left, with a shorter page between them that was left
 * at its top or scrolled (Firefox and Chromium each restore one of these wrong on their own,
 * #3577), and leave the scroll to a page that keeps its own.
 * @param {import("@playwright/test").Browser} browser
 */
async function placesLeft(browser) {
  const name = "back and forward return to the place each page was left, a shorter page between them";
  await reportChecksAfter((record) => withPage(browser, name, async (page) => {
    await page.setViewportSize({ width: 360, height: 200 });
    await page.goto(`${base}/news`);
    // Without the Navigation API each page is a full load, whose place is the browser's to restore.
    const swaps = await page.evaluate(() => {
      /** @type {any} */ (window).__marker = 1;
      return "navigation" in window;
    });
    /** Scrolls the page to `y` as far as it goes, and lets the browser note it. @param {number} y */
    const leaveAt = async (y) => {
      const at = await page.evaluate(async (y) => {
        scrollTo(0, y);
        await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        return Math.round(scrollY);
      }, y);
      await page.waitForTimeout(100);
      return at;
    };
    /** Where the page ends up, once it is the one titled `title`. @param {string} title */
    const landed = async (title) => {
      await page.waitForFunction((title) => document.title.startsWith(title), title, { timeout: 5000 });
      await page.waitForTimeout(300);
      return page.evaluate(() => Math.round(scrollY));
    };
    const steps = [];
    for (const [news, alerts] of [[1000, 0], [1000, 200], [300, 1e6]]) {
      const left = [await leaveAt(news)];
      await page.evaluate(() => /** @type {HTMLElement} */ (document.querySelector('header nav a[href="/alerts"]')).click());
      await landed("Alerts");
      left.push(await leaveAt(alerts));
      await page.goBack();
      const back = await landed("News");
      await page.goForward();
      const forward = await landed("Alerts");
      await page.goBack();
      steps.push({ left, back: [back, forward], again: await landed("News") });
    }
    const same = await page.evaluate(() => /** @type {any} */ (window).__marker === 1);
    record(name, same === swaps && steps.every(({ left, back, again }) => left[0] > 0 && left[0] === back[0] && left[1] === back[1] && again === left[0]), JSON.stringify({ same, steps }));
  }));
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
  await placesLeft(browser);
  // The submit failed on purpose above; the browser logs that request.
  const unexpected = errors.filter((e) => !e.includes("ERR_INTERNET_DISCONNECTED"));
  check("no console errors", unexpected.length === 0, unexpected.join(" | "));
  errors.length = 0;
}
