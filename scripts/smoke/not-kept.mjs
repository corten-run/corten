import { steady } from "../lib/steady.mjs";
import { base, check, driverStep, skip, withContext, withCleanup, openPage } from "./helpers.mjs";

/** What a statement says (`/smoke/kept`, `statement_of`). */
const SAID = "1,234.56";
/**
 * One thing a document of the tab showed: which document, what happened (`new` or `kept`, a
 * `pageshow` of either kind; `visible`; `now`, a change), its heading, whether it says the statement
 * anywhere, what is typed in its field, the id of what has focus, and why Chromium had not kept a new one.
 * @typedef {{ doc: string, event: string, path: string, title: string, says: boolean, draft: string, focus: string, why?: string }} Shown
 */

/**
 * An answer nothing may keep (`no_store`) that the runtime drew into a document the browser may
 * keep: once the document is left, nothing of the answer is there again, for a script or on the
 * screen, until the server is asked. A document that holds none is shown again as it was left.
 * Playwright turns the back/forward cache off, so this takes a browser of its own with it on:
 * Chromium whole, in its new headless mode, and Firefox with its session cache. Playwright cannot
 * read a kept document in Firefox: each document writes what it shows to `localStorage`, from before
 * the page's own scripts, and another tab reads that.
 * @param {import("@playwright/test").Browser} browser @param {boolean} signsIn
 */
export async function notKept(browser, signsIn) {
  const type = browser.browserType();
  await drawnBefore(browser, "made again from the HTTP cache");
  await notHeldBack(browser);
  if (type.name() === "webkit" || !signsIn) return skip("an answer nothing may keep is not shown again", "Playwright's WebKit keeps no document");
  const keeping = steady(await type.launch(
    type.name() === "chromium"
      ? { channel: "chromium", ignoreDefaultArgs: ["--disable-back-forward-cache"] }
      : { firefoxUserPrefs: { "browser.sessionhistory.max_total_viewers": 4, "fission.bfcacheInParent": true } },
  ));
  await withCleanup(async () => {
    await cases(keeping, type.name() === "chromium");
    // The driver cannot read a document Firefox kept: `cases` reads those.
    if (type.name() === "chromium") await drawnBefore(keeping, "kept by the browser"), await readsOnceBack(keeping);
  }, () => keeping.close());
}

/**
 * How many times the server was asked for the page at `path` (`count` in the smoke's routes). By the
 * driver's own request: a route on the page's would turn the browser's HTTP cache off.
 * @param {import("@playwright/test").BrowserContext} context @param {string} path
 */
const askedFor = async (context, path) => Number(await (await context.request.get(`${base}/smoke/asked?of=${encodeURIComponent(path)}`)).text());

/**
 * Once a write changed a cookie, or may have, Back asks the server for a page drawn before
 * it, whether the browser kept its document or makes it again from its HTTP cache, and in whichever
 * document or tab the write was sent. Before such a write nothing is stored for it. A page with no
 * such write since it was drawn is shown as it was left.
 * Each case reads what the page shows and whether the server was asked. The HTTP cache is on, as no
 * request is routed; that a link alone has Back ask for nothing is the check that it is.
 * @param {import("@playwright/test").Browser} browser the smoke's own, which keeps no document, or one that does
 * @param {string} how
 */
async function drawnBefore(browser, how) {
  const other = "/smoke/kept";
  /**
   * A tab at `path` as `ann`, left by `leave` with a draft typed, and Back.
   * @param {string} what @param {string} path
   * @param {(tab: { page: import("@playwright/test").Page, press: (action: string) => Promise<unknown>, link: (to: string, reload?: boolean) => Promise<void> }) => Promise<unknown>} leave
   * @param {{ asks: boolean, signedOut?: boolean, stores?: boolean, from?: string, itself?: boolean, place?: string, clock?: number }} then `from`: the page the
   *   tab starts at, `leave` going to `path` itself; `itself`: the browser may ask as it makes the document again; `place`: the address's `#id`;
   *   `clock`: how far the machine's was moved forward since the browser started, in ms: `performance.timeOrigin` stays behind in Firefox
   */
  const back = (what, path, leave, { asks, signedOut = asks, stores = true, from = path, itself = false, place = "", clock = 0 }) => withContext(browser, `drawn before a write (${how}): ${what}`, async (context) => {
    await driverStep(`${what}: set the guest`, context.addCookies([{ name: "guest", value: "ann", url: base }]));
    if (!stores) await context.addInitScript(() => Object.defineProperty(window, "sessionStorage", { get: () => { throw new DOMException("refused", "SecurityError"); } }));
    if (clock) await context.addInitScript((clock) => {
      const now = Date.now;
      Date.now = () => now() + clock;
    }, clock);
    const page = await openPage(context, what);
    await page.goto(`${base}${from}${place}`);
    const typed = from === path && (await page.$("textarea")) !== null;
    if (typed) await page.fill("textarea", "a draft");
    await leave({
      page,
      /** Sends the page's first patch form to `action`, whose answer is drawn or leads elsewhere. */
      press: async (action) => {
        const answered = page.waitForResponse((r) => new URL(r.url()).pathname === action.split("?")[0], { timeout: 8000 });
        await page.evaluate((action) => {
          const form = /** @type {HTMLFormElement} */ (document.querySelector("main form[data-patch]"));
          form.action = action;
          // What a patch of the guest pages' takes the place of, in a page that has none.
          if (!document.querySelector("#guest-said")) form.after(Object.assign(document.createElement("p"), { id: "guest-said" }));
          form.requestSubmit();
        }, action);
        await answered;
        await page.waitForTimeout(300);
      },
      /** Follows a link to a page in another layout, which opens in a document of its own; `reload` by the browser's own navigation. */
      link: async (to, reload) => {
        await page.evaluate(([to, reload]) => {
          const link = /** @type {HTMLAnchorElement} */ (document.querySelector("main a"));
          link.href = to;
          link.toggleAttribute("data-reload", reload);
        }, /** @type {const} */ ([to, !!reload]));
        if (new URL(page.url()).pathname === path) await page.evaluate(() => void ((/** @type {any} */ (window)).left = true));
        await page.click("main a");
        await page.waitForURL(`**${to}`, { timeout: 8000 });
        await page.waitForTimeout(300);
      },
    });
    // WebKit takes no cookie change from an answer over http (each is `Secure`): made for it here.
    if (signedOut) await driverStep(`${what}: sign out`, context.clearCookies({ name: "guest" }));
    const before = await askedFor(context, path);
    await page.evaluate(() => void setTimeout(() => window.history.back()));
    // Past the time a second document would take, if this one were asked for again and again.
    const shown = () => page.waitForFunction((path) => location.pathname === path && document.readyState === "complete" && document.querySelector("main") && !document.querySelector("[aria-busy]"), path, { timeout: 8000 }).catch(() => {});
    await shown();
    await page.waitForTimeout(700);
    await shown();
    const [who, draft, anew] = await page.evaluate(() => [
      document.querySelector("header")?.textContent?.replace(/\s+/g, " ").trim() ?? "",
      document.querySelector("textarea")?.value ?? "",
      // Neither the document that was left nor one the browser made again for Back.
      !(/** @type {any} */ (window).left) && /** @type {PerformanceNavigationTiming} */ (performance.getEntriesByType("navigation")[0]).type !== "back_forward",
    ]);
    const asked = (await askedFor(context, path)) - before;
    check(`Back, to a page ${how}, ${asks ? "asks the server once" : "shows it as it was left"}: ${what}`,
      page.url() === `${base}${path}${place}` && (asks ? asked === 1 && who.includes("ann") === (!signedOut && typed) && draft === "" : (asked === 0 || itself) && !anew && draft === "a draft"),
      `asked ${asked}, shows "${who}", typed "${draft}"${anew ? ", in another document" : ""}, at ${page.url()}`);
  });
  const out = "/smoke/guest/write/out-in-place";
  for (const [layout, path] of [["a layout that streams", "/smoke/guest"], ["a layout that streams nothing", "/smoke/guest/in/who-still"]]) {
    await back(`${layout}, a sign-out by a patch, then a link`, path, async ({ press, link }) => (await press(out), link(other)), { asks: true });
    await back(`${layout}, a sign-out by a redirect to another layout`, path, async ({ page, press }) => {
      await page.evaluate(() => void ((/** @type {any} */ (window)).left = true));
      await press("/smoke/guest/write/out?around=none-live");
      await page.waitForFunction(() => location.pathname.endsWith("/none-live") && !(/** @type {any} */ (window).left) && document.readyState === "complete", null, { timeout: 8000 });
    }, { asks: true });
    await back(`${layout}, a link, then a sign-out there`, path, async ({ press, link }) => (await link(other), press(out)), { asks: true });
    await back(`${layout}, a link the browser follows itself, then a sign-out there`, path, async ({ press, link }) => (await link(other, true), press(out)), { asks: true });
    await back(`${layout}, a sign-out by a patch, then a link the browser follows itself`, path, async ({ press, link }) => (await press(out), link(other, true)), { asks: true });
    await back(`${layout}, a sign-out answered with its own page, then a link`, path, async ({ press, link }) => (await press("/smoke/guest/write/out-with-page"), link(other)), { asks: true });
    await back(`${layout}, a link alone`, path, ({ link }) => link(other), { asks: false });
    for (const [when, clock] of /** @type {const} */ ([["", 0], [", once the machine's clock was moved forward", 3_600_000]])) {
      await back(`${layout}, a link from a page loaded after the write${when}`, path, async ({ page, press, link }) => {
        await press("/smoke/guest/write/roll-in-place");
        await link(path);
        await page.fill("textarea", "a draft");
        await link(other);
        // WebKit asks, with any runtime, and puts back what was typed.
      }, { asks: false, from: other, itself: browser.browserType().name() === "webkit", clock });
    }
  }
  const path = "/smoke/guest/in/who-still";
  await withContext(browser, `drawn before a write (${how}): what is stored`, async (context) => {
    await driverStep("what is stored: set the guest", context.addCookies([{ name: "guest", value: "ann", url: base }]));
    const page = await openPage(context, "what is stored");
    const stored = () => page.evaluate(() => [Object.keys(localStorage), Object.keys(sessionStorage)]);
    await page.goto(`${base}${path}`);
    const first = await stored();
    // The runtime's own navigation (it keeps the link followed for the focus), a write that changes no
    // cookie, and pages in documents of their own.
    await page.click(`main a[href="${path}"]`);
    await page.goto(`${base}${other}`);
    await page.click('main button:text-is("in-main")');
    await page.waitForFunction((SAID) => document.documentElement.textContent?.includes(SAID), SAID, { timeout: 8000 });
    await page.goto(`${base}/smoke/guest`);
    const then = await stored();
    check(`nothing is stored before a write changed a cookie, on a page ${how}`, !first.flat().length && !then[0]?.length && !then[1]?.includes("corten-asker"), JSON.stringify([first, then]));
  });
  await back("a write the user left before its answer came", path, async ({ page, link }) => {
    const sent = page.waitForRequest((r) => r.url().endsWith("/write/slowly"));
    await page.evaluate(() => {
      const form = /** @type {HTMLFormElement} */ (document.querySelector("main form[data-patch]"));
      form.action = "/smoke/kept/write/slowly";
      form.requestSubmit();
    });
    await sent;
    await link(other, true);
  }, { asks: true, signedOut: false });
  await back("a page at a place on it, a link, then a sign-out there", path, async ({ press, link }) => (await link(other), press(out)), { asks: true, place: "#guest-foot" });
  await back("a link, then a sign-out there and a script that clears the storage", path, async ({ page, press, link }) => {
    await link(other);
    await press(out);
    await page.evaluate(() => (sessionStorage.clear(), localStorage.clear()));
  }, { asks: true });
  await back("a link, then a sign-out in another tab", path, async ({ page, link }) => {
    await link(other, true);
    const second = await openPage(page.context(), "the other tab");
    await second.goto(`${base}/smoke/guest/everyone`);
    const answered = second.waitForResponse("**" + out);
    await second.click('main button:text-is("out-in-place")');
    await answered;
    await second.waitForTimeout(300);
    await second.close();
  }, { asks: true });
  await back("a page with the handlers runtime, a link, then a sign-out there", "/smoke/handlers", async ({ press, link }) => (await link(other), press(out)), { asks: true });
  await back("a tab without session storage, a link alone", path, ({ link }) => link(other), { asks: true, signedOut: false, stores: false });
}

/**
 * A page that reads itself again goes on doing so once a link the runtime left to the browser turned
 * out to lead to no page: a download, or an answer with nothing (204). So it does once a write
 * changed a cookie, where its layout streams. A page the link does lead to comes, whatever the layout
 * holds and with no write too, though it is slow and the page that is left reads itself each second.
 * @param {import("@playwright/test").Browser} browser
 */
async function notHeldBack(browser) {
  const path = "/smoke/guest/in/none-again";
  const links = [["a download", "/smoke/file"], ["an answer with nothing", "/smoke/nothing"]];
  for (const [what, to, signsOut] of [...links, ...links.map(([what, to]) => [`${what}, after a sign-out`, to, "signs out"])]) {
    await withContext(browser, `not held back: ${what}`, async (context) => {
      await driverStep(`${what}: set the guest`, context.addCookies([{ name: "guest", value: "ann", url: base }]));
      const page = await openPage(context, what);
      await page.goto(`${base}${path}`);
      if (signsOut) await signOut(page);
      await page.evaluate((to) => void (/** @type {HTMLAnchorElement} */ (document.querySelector("main a")).href = to), to);
      // The runtime's fetch, then the browser's own.
      let answers = 0;
      page.on("response", (r) => void (new URL(r.url()).pathname === to && answers++));
      await page.click("main a");
      await page.waitForTimeout(1000);
      const before = await askedFor(context, path);
      await page.waitForTimeout(4000);
      const reads = (await askedFor(context, path)) - before;
      check(`a page that reads itself again goes on after a link to ${what}`, reads >= 2 && page.url() === `${base}${path}`, `${reads} reads in 4 s at ${page.url()}, after ${answers} answers to the link`);
    });
  }
  for (const [layout, path] of [["a layout that streams", "/smoke/guest/in/none-again"], ["a layout that streams nothing", "/smoke/kept/again"]]) for (const signsOut of [true, false]) {
    const to = path === "/smoke/kept/again" ? "/smoke/guest/everyone" : "/smoke/kept", what = `a slow page, from ${layout}, ${signsOut ? "after a sign-out" : "with no write"}`;
    await withContext(browser, `not held back: ${what}`, async (context) => {
      await driverStep(`${what}: set the guest`, context.addCookies([{ name: "guest", value: "ann", url: base }]));
      const page = await openPage(context, what);
      await page.goto(`${base}${path}`);
      let asked = 0;
      // The browser's own read alone, long enough for the page that is left to read itself.
      await page.route(`**${to}`, async (route) => {
        if (route.request().isNavigationRequest()) (asked += 1), await new Promise((done) => setTimeout(done, 3500));
        await route.continue();
      });
      if (signsOut) await signOut(page);
      await followTo(page, to);
      const came = await page.waitForFunction((to) => location.pathname === to && !(/** @type {any} */ (window).left) && document.querySelector("main"), to, { timeout: 12_000 }).then(() => true, () => false);
      check(`a link from a page that reads itself again leads to ${what}`, came, `asked ${asked} times, at ${page.url()}`);
    });
  }
}

/**
 * A page that reads itself again goes on doing so once the browser shows the document it kept, though
 * the link it was left by, to a page in another layout, held back its reads until that page came.
 * @param {import("@playwright/test").Browser} browser one that keeps documents, and that the driver can read them in
 */
async function readsOnceBack(browser) {
  const path = "/smoke/guest/in/none-again", what = "Back to a page that reads itself again";
  await withContext(browser, what, async (context) => {
    const page = await openPage(context, what);
    await page.goto(`${base}${path}`);
    await followTo(page, "/smoke/kept");
    await page.waitForFunction(() => location.pathname === "/smoke/kept" && !(/** @type {any} */ (window).left) && document.readyState === "complete", null, { timeout: 8000 });
    await page.waitForTimeout(300);
    await page.evaluate(() => void setTimeout(() => window.history.back()));
    const kept = await page.waitForFunction(() => location.pathname.endsWith("/none-again") && /** @type {any} */ (window).left, null, { timeout: 8000 }).then(() => true, () => false);
    const before = await askedFor(context, path);
    await page.waitForTimeout(4000);
    const reads = (await askedFor(context, path)) - before;
    check("a page that reads itself again goes on once Back shows the document the browser kept", kept && reads >= 2, `${reads} reads in 4 s, the document ${kept ? "" : "not "}kept`);
  });
}

/**
 * Follows the page's first link in `main`, to a page in another layout, and marks the document left. In
 * one step: a page that reads itself draws the link anew.
 * @param {import("@playwright/test").Page} page @param {string} to
 */
const followTo = (page, to) => page.evaluate((to) => {
  const link = /** @type {HTMLAnchorElement} */ (document.querySelector("main a"));
  link.href = to;
  /** @type {any} */ (window).left = true;
  setTimeout(() => link.click());
}, to);

/** Signs out by the page's first patch form, whose answer is a patch. @param {import("@playwright/test").Page} page */
async function signOut(page) {
  await page.evaluate(() => {
    const form = /** @type {HTMLFormElement} */ (document.querySelector("main form[data-patch]"));
    form.action = "/smoke/guest/write/out-in-place";
    // What the patch takes the place of, in a page that has none.
    if (!document.querySelector("#guest-said")) form.after(Object.assign(document.createElement("p"), { id: "guest-said" }));
    form.requestSubmit();
  });
  await page.waitForFunction(() => document.querySelector("#guest-said")?.textContent === "Signed out in place", null, { timeout: 8000 });
}

/** @param {import("@playwright/test").Browser} browser @param {boolean} chromium */
async function cases(browser, chromium) {
  /**
   * A tab at `path` as `ann`.
   * @param {string} name @param {string} path
   * @param {(tab: Awaited<ReturnType<typeof open>>) => Promise<void>} run
   */
  const tab = (name, path, run) => withContext(browser, name, async (context) => run(await open(context, name, path)));

  /** @param {import("@playwright/test").BrowserContext} context @param {string} name @param {string} path */
  const open = async (context, name, path) => {
    await driverStep(`${name}: set the guest`, context.addCookies([{ name: "guest", value: "ann", url: base }]));
    await context.addInitScript((SAID) => {
      if (location.pathname === "/smoke/scope") return;
      const doc = Math.random().toString(36).slice(2);
      let last = "";
      const note = (/** @type {string} */ event) => {
        const title = document.querySelector("main h1")?.textContent ?? "";
        const says = document.documentElement?.outerHTML.includes(SAID) ?? false;
        const draft = document.querySelector("textarea")?.value ?? "";
        const focus = document.activeElement?.id ?? "";
        const now = `${location.pathname} ${title} ${says} ${draft} ${focus}`;
        if (event === "now" && now === last) return;
        last = now;
        const all = JSON.parse(localStorage.getItem("shown") ?? "[]");
        // Why Chromium loaded a document it could have kept.
        const why = event === "new" ? /** @type {any} */ (performance.getEntriesByType("navigation")[0])?.notRestoredReasons?.reasons?.map((/** @type {any} */ one) => one.reason).join() : "";
        localStorage.setItem("shown", JSON.stringify([...all, { doc, event, path: location.pathname, title, says, draft, focus, why }]));
      };
      document.addEventListener("visibilitychange", () => document.hidden || note("visible"));
      addEventListener("pageshow", ({ persisted }) => {
        note(persisted ? "kept" : "new");
        const link = persisted && localStorage.getItem("follow");
        if (link) localStorage.removeItem("follow"), setTimeout(() => /** @type {HTMLElement | null} */ (document.querySelector(link))?.click(), 50);
      });
      setInterval(note, 25, "now");
    }, SAID);
    const log = await openPage(context, `${name}: the log`);
    await log.goto(`${base}/smoke/scope`);
    const page = await openPage(context, name);
    await page.goto(`${base}${path}`);
    /** Waits until what was shown since `from` is `done`, or 8 s. @param {number} from @param {"loaded" | "says" | "kept" | "focus"} done */
    const shown = async (from, done) => {
      await log.waitForFunction(([from, done]) => {
        /** @type {Shown[]} */
        const since = JSON.parse(localStorage.getItem("shown") ?? "[]").slice(from);
        return since.some((one) => (done === "says" ? one.says : done === "focus" ? one.focus : one.event === (done === "loaded" ? "new" : "kept")));
      }, /** @type {const} */ ([from, done]), { timeout: 8000 }).catch(() => {});
      return /** @type {Shown[]} */ (await log.evaluate((from) => JSON.parse(localStorage.getItem("shown") ?? "[]").slice(from), from));
    };
    return {
      page,
      log,
      context,
      shown,
      count: async () => (await shown(0, "loaded")).length,
      /** Waits until the tab's page says the statement, or 8 s. */
      says: () => page.waitForFunction((SAID) => document.documentElement.textContent?.includes(SAID), SAID, { timeout: 8000 }),
      press: (/** @type {string} */ what) => page.click(`main button:text-is("${what}")`),
      follow: async (/** @type {string} */ link, /** @type {string} */ path) => {
        await page.click(link);
        await page.waitForFunction((path) => location.pathname === path && !document.querySelector("[aria-busy]"), path, { timeout: 8000 });
      },
      /** Leaves by `link`, which the browser follows itself, does `before` and comes back: the count of what was shown before that. */
      leaveAndBack: async (link = "#out", before = async () => {}) => {
        await page.evaluate(() => void ((/** @type {any} */ (window)).left = true));
        await page.click(link);
        await page.waitForFunction(() => !(/** @type {any} */ (window)).left && document.readyState === "complete", null, { timeout: 8000 });
        await before();
        const from = (await shown(0, "loaded")).length;
        await page.evaluate(() => void setTimeout(() => window.history.back()));
        return from;
      },
    };
  };
  const events = (/** @type {Shown[]} */ all) => all.map((one) => `${one.event} ${one.path} (${one.title || "no heading"})${one.says ? " says it" : ""}${one.draft && ` "${one.draft}"`}${one.focus && ` at ${one.focus}`}${one.why ? ` (${one.why})` : ""}`).join(", ");
  /** Whether the document came back from the browser's cache at all. @param {Shown[]} all */
  const kept = (all) => all.some((one) => one.event === "kept");

  /** @type {[string, string, (tab: Awaited<ReturnType<typeof open>>) => Promise<unknown>][]} */
  const draws = [
    ["a page reached by a link", "/smoke/kept", (tab) => tab.page.click("#to-statement")],
    ["a page that reads itself again", "/smoke/kept", async (tab) => {
      await tab.page.click("#to-again");
      await tab.says();
      // Left between two reads: Firefox keeps no document with one on its way.
      await tab.page.waitForResponse("**/smoke/kept/again");
      await tab.page.waitForTimeout(100);
    }],
    ["the page a write redirected to", "/smoke/kept", (tab) => tab.press("to-statement")],
    ["a write's own page", "/smoke/kept", (tab) => tab.press("with-page")],
    ["a patch in the page", "/smoke/kept", (tab) => tab.press("in-main")],
    ["a part the page waited for", "/smoke/kept", (tab) => tab.page.click("#to-part")],
    ["a part read again after a write", "/smoke/kept", (tab) => tab.press("later")],
    ["a write's own page, with another page since", "/smoke/kept", async (tab) => {
      await tab.press("with-page");
      await tab.says();
      await tab.follow("#to-kept", "/smoke/kept");
    }],
    ["a patch beside the page, with another page since", "/smoke/kept", async (tab) => {
      await tab.press("beside");
      await tab.says();
      await tab.follow("#to-statement", "/smoke/kept/statement");
      await tab.follow("#to-kept", "/smoke/kept");
    }],
    ["a page beside a live region", "/smoke/kept?live=true", (tab) => tab.page.click("#to-statement")],
  ];
  for (const [what, path, draw] of draws) {
    await tab(`not kept: ${what}`, path, async (tab) => {
      await draw(tab);
      await tab.says();
      const since = await tab.shown(await tab.leaveAndBack(), "loaded");
      // Firefox keeps no document with an open stream.
      const came = kept(since) || (!chromium && path.includes("live"));
      check(`an answer nothing may keep, ${what}, is not shown by Back after a sign-out`, came && since.length > 0 && !since.some((one) => one.says), events(since));
    });
  }

  await tab("not kept: still signed in", "/smoke/kept", async (tab) => {
    await tab.page.click("#to-statement");
    await tab.says();
    await tab.page.focus("#leave");
    const from = await tab.leaveAndBack("#leave");
    await tab.shown(from, "focus");
    const since = await tab.shown(from, "says");
    const last = since.at(-1);
    check("Back to a page nothing may keep asks the server for it, which shows it to a guest still signed in, at the link they left by",
      kept(since) && since.some((one) => one.event === "new") && last?.says === true && last.focus === "leave" && since.every((one) => !one.says || one.doc === last.doc), events(since));
  });

  // The page is taken off the document as it is left, which must not move it: the link followed takes
  // focus without a scroll to it.
  await tab("not kept: a patch, then a link far down the page", "/smoke/kept", async (tab) => {
    await tab.context.addInitScript(() => {
      const tall = new CSSStyleSheet();
      tall.replaceSync("#leave { display: block; margin-top: 3000px }");
      document.adoptedStyleSheets = [tall];
    });
    await tab.page.reload();
    await tab.press("in-main");
    await tab.says();
    const place = () => tab.page.evaluate(() => {
      const link = document.querySelector("#leave")?.getBoundingClientRect();
      return { y: Math.round(scrollY), inView: !!link && link.top >= 0 && link.bottom <= innerHeight, focus: document.activeElement?.id };
    });
    await tab.page.focus("#leave");
    await tab.page.waitForTimeout(200);
    const before = await place();
    const from = await tab.leaveAndBack("#leave");
    const since = await tab.shown(from, "focus");
    const back = await place();
    // The page asked for again is the server's, which lacks the patch: a line or two shorter.
    check("Back to a page a patch nothing may keep was drawn in opens where it was left, at the link they left by",
      kept(since) && since.some((one) => one.event === "new") && before.inView && back.inView && back.focus === "leave" && before.y > 2000 && Math.abs(back.y - before.y) < 200, `${JSON.stringify({ before, back })}; ${events(since)}`);
  });
  // Two pages the runtime drew into one document, left for another: Firefox shows the document it
  // kept with the second page, though its history is at the first.
  for (const signsOut of [false, true]) {
    const what = `Back by two pages at once${signsOut ? ", after a sign-out" : ""}`;
    const [first, second] = ["/smoke/guest/in/who-still", "/smoke/guest/everyone"];
    await tab(`not kept: ${what}`, first, async (tab) => {
      await tab.page.fill("textarea", "the first draft");
      await tab.follow(`main a[href="${second}"]`, second);
      await tab.page.fill("textarea", "the second draft");
      await tab.page.goto(`${base}/smoke/kept`);
      if (signsOut) await signOut(tab.page);
      const from = await tab.count();
      await tab.page.evaluate(() => void setTimeout(() => window.history.go(-2)));
      await tab.log.waitForFunction(([from, first]) => JSON.parse(localStorage.getItem("shown") ?? "[]").slice(from).some((/** @type {Shown} */ one) => one.event === "new" && one.path === first && one.title === "In"), /** @type {const} */ ([from, first]), { timeout: 8000 }).catch(() => {});
      // It is there, whole: `new` is its load. A second load would show without having come, however slow
      // the server: the runtime takes the page off the document, its heading too, before it asks again.
      await tab.page.waitForTimeout(500);
      const since = await tab.shown(from, "loaded");
      const last = since.at(-1);
      // Loaded once: a document that found itself behind its history again would load without end.
      check(`${what} shows the first of them${signsOut ? ", with nothing typed there" : ", not what was typed in the second"}`,
        last?.path === first && last.title === "In" && ["", ...(signsOut ? [] : ["the first draft"])].includes(last.draft) && since.filter((one) => one.event === "new").length === 1, events(since));
    });
  }
  await tab("not kept: a page that asks before it is left", "/smoke/kept", async (tab) => {
    await tab.page.click("#to-statement");
    await tab.says();
    await tab.page.evaluate(() => addEventListener("beforeunload", (event) => localStorage.getItem("ask") && event.preventDefault()));
    let asked = 0;
    tab.page.on("dialog", (dialog) => ((asked += 1), dialog.dismiss()));
    const from = await tab.leaveAndBack("#leave", () => tab.log.evaluate(() => localStorage.setItem("ask", "1")));
    const since = await tab.shown(from, "loaded");
    check("Back to a page nothing may keep loads it whatever its beforeunload asks, for nothing of it is left to lose",
      kept(since) && since.some((one) => one.event === "new") && asked === 0, `${asked} asked; ${events(since)}`);
  });

  await tab("not kept: an ordinary page after it", "/smoke/kept", async (tab) => {
    await tab.page.click("#to-statement");
    await tab.says();
    await tab.follow("#to-kept", "/smoke/kept");
    await tab.page.fill("textarea", "a draft");
    const since = await tab.shown(await tab.leaveAndBack("#leave"), "kept");
    check("an ordinary page in the place of one nothing may keep is shown by Back as it was left, with what was typed",
      kept(since) && since.every((one) => one.event !== "new" && !one.says && one.draft === "a draft"), events(since));
  });

  await tab("not kept: a page fetched ahead", "/smoke/kept", async (tab) => {
    const ahead = tab.page.waitForResponse((r) => r.url().endsWith("/smoke/kept/statement"), { timeout: 8000 });
    await tab.page.hover("#to-statement");
    await ahead;
    await tab.page.waitForTimeout(200);
    await tab.log.evaluate(() => localStorage.setItem("follow", "#to-statement"));
    const from = await tab.leaveAndBack();
    await tab.log.waitForFunction((from) => JSON.parse(localStorage.getItem("shown") ?? "[]").slice(from).some((/** @type {Shown} */ one) => one.path === "/smoke/kept/statement"), from, { timeout: 8000 }).catch(() => {});
    const since = await tab.shown(from, "kept");
    check("a page nothing may keep, fetched ahead of a link, is asked for again after Back",
      kept(since) && since.at(-1)?.path === "/smoke/kept/statement" && !since.some((one) => one.says), events(since));
  });

  for (const [what, press] of [["a patch", "slowly"], ["a write's own page", "page-slowly"]]) {
    await tab(`not kept: ${what} on its way`, "/smoke/kept", async (tab) => {
      const sent = tab.page.waitForRequest((r) => r.url().endsWith(`/write/${press}`));
      await tab.press(press);
      await sent;
      const since = await tab.shown(await tab.leaveAndBack(), "loaded");
      check(`an answer nothing may keep, ${what}, that comes after the page was left is not drawn by Back`,
        (kept(since) || !chromium) && since.some((one) => one.event === "new") && !since.some((one) => one.says), events(since));
    });
  }
  await tab("not kept: a page not left", "/smoke/kept", async (tab) => {
    await tab.page.click("#to-statement");
    await tab.says();
    await tab.page.fill("textarea", "a draft");
    await Promise.all([tab.page.waitForEvent("download"), tab.page.click("#download")]);
    await tab.page.evaluate(() => addEventListener("beforeunload", (event) => event.preventDefault()));
    const asked = tab.page.waitForEvent("dialog");
    const pressed = tab.page.click("#leave", { noWaitAfter: true });
    await (await asked).dismiss();
    await pressed;
    const all = await tab.shown(0, "says");
    const now = await tab.page.evaluate((SAID) => [document.documentElement.textContent?.includes(SAID), document.querySelector("textarea")?.value], SAID);
    check("a page nothing may keep stays whole, with what was typed, past a download and a leave the user cancelled",
      now[0] === true && now[1] === "a draft" && new Set(all.map((one) => one.doc)).size === 1, `${JSON.stringify(now)}; ${events(all)}`);
  });

  await tab("not kept: the page's own listeners", "/smoke/kept", async (tab) => {
    await tab.page.click("#to-statement");
    await tab.says();
    await tab.page.fill("textarea", "a draft");
    await tab.page.evaluate(() => {
      const save = (/** @type {string} */ as) => localStorage.setItem(as, document.querySelector("textarea")?.value ?? "none");
      addEventListener("pagehide", () => save("pagehide"));
      document.addEventListener("visibilitychange", () => document.hidden && save("visibilitychange"));
    });
    await tab.leaveAndBack("#leave");
    const saved = await tab.log.evaluate(() => [localStorage.getItem("pagehide"), localStorage.getItem("visibilitychange")]);
    check("the app's own listeners read a page nothing may keep a last time as it is left", saved.every((one) => one === "a draft"), JSON.stringify(saved));
  });

  // To a page of another layout, which the browser opens in a document of its own.
  for (const [what, path, signsOut, where] of /** @type {const} */ ([
    ["a sign-out where the layout streams for the visitor", "/smoke/kept?live=true", true, ""],
    ["a sign-out where the layout streams nothing", "/smoke/kept", true, ""],
    ["a link", "/smoke/kept", false, ""],
    ["a link, with a sign-out there,", "/smoke/kept", true, "there"],
    ["a link, with a sign-out in another tab,", "/smoke/kept", true, "in another tab"],
  ])) {
    await tab(`not kept: ${what} to a page in another layout`, path, async (tab) => {
      await tab.page.evaluate((itself) => {
        /** @type {HTMLFormElement} */ (document.querySelector('form[action$="/in-main"]')).action = "/smoke/guest/write/out-to-everyone";
        const link = /** @type {HTMLAnchorElement} */ (document.querySelector("#to-kept"));
        link.href = "/smoke/guest/everyone";
        // By a link the browser follows itself Firefox keeps the page left, and by the runtime's it does not.
        link.toggleAttribute("data-reload", itself);
      }, where !== "");
      await tab.page.fill("textarea", "a draft");
      let before = 0;
      const from = await tab.leaveAndBack(signsOut && !where ? 'main button:text-is("in-main")' : "#to-kept", async () => {
        if (where) {
          const page = where === "there" ? tab.page : await openPage(tab.context, "the other tab");
          if (page !== tab.page) await page.goto(`${base}/smoke/guest/everyone`);
          const answered = page.waitForResponse("**/smoke/guest/write/out-in-place");
          await page.click('main button:text-is("out-in-place")');
          await answered;
          await page.waitForFunction(() => document.querySelector("#guest-said")?.textContent === "Signed out in place", null, { timeout: 8000 });
        }
        before = await askedFor(tab.context, "/smoke/kept");
      });
      await tab.shown(from, signsOut || !chromium ? "loaded" : "kept");
      await tab.log.waitForTimeout(300);
      const since = await tab.shown(from, signsOut || !chromium ? "loaded" : "kept");
      const asked = (await askedFor(tab.context, "/smoke/kept")) - before;
      const last = since.at(-1);
      // A page that sent the write was emptied as it was left. One that did not learns of the write as
      // it is shown again, so of that one what counts is what stays.
      const left = !where && since.some((one) => (one.event === "visible" || one.event === "kept") && one.draft);
      check(`Back after ${what} to a page in another layout ${signsOut ? "asks the server for the page left" : "shows the page as it was left"}`,
        last?.path === "/smoke/kept" && (signsOut ? asked === 1 && !left && !last.draft : asked === 0 && (kept(since) || !chromium) && last.draft === "a draft"), `asked ${asked}; ${events(since)}`);
    });
  }

  // By a link, from a page drawn after such a write: beside what the last visitor's layout drew,
  // after a patch, or with its own layout, after a redirect.
  const around = "/smoke/guest/in/who-still";
  for (const [what, press, asks] of /** @type {const} */ ([
    ["a patch that changed a cookie", "roll-in-place", true],
    ["a redirect that changed a cookie", "roll", false],
  ])) {
    await tab(`not kept: another page after ${what}, then a page in another layout`, around, async (tab) => {
      const drawn = async (/** @type {() => Promise<void>} */ act) => {
        await tab.page.evaluate(() => void (/** @type {any} */ (document.querySelector("main > *")).left = true));
        await act();
        await tab.page.waitForFunction(() => !(/** @type {any} */ (document.querySelector("main > *")).left) && !document.querySelector("[aria-busy]"), null, { timeout: 8000 });
      };
      if (asks) {
        await tab.press(press);
        await tab.page.waitForFunction(() => document.querySelector("#guest-said")?.textContent === "Kept in place", null, { timeout: 8000 });
        await drawn(() => tab.page.click(`main a[href="${around}"]`));
      } else await drawn(() => tab.press(press));
      await tab.page.evaluate(() => void (/** @type {HTMLAnchorElement} */ (document.querySelector('main a[href="/smoke/guest"]')).href = "/smoke/kept"));
      await tab.page.fill("textarea", "a draft");
      let before = 0;
      const from = await tab.leaveAndBack('main a[href="/smoke/kept"]', async () => void (before = await askedFor(tab.context, around)));
      await tab.shown(from, asks || !chromium ? "loaded" : "kept");
      await tab.log.waitForTimeout(300);
      const since = await tab.shown(from, asks || !chromium ? "loaded" : "kept");
      const asked = (await askedFor(tab.context, around)) - before;
      const left = since.some((one) => (one.event === "visible" || one.event === "kept") && one.draft);
      // A document Firefox did not keep it asks for itself, before the runtime does: the last answer
      // to that address, which its cache holds, was one to the runtime.
      check(`Back to a page drawn after ${what}, from a page in another layout, ${asks ? "asks the server for it" : "shows it as it was left"}`,
        since.at(-1)?.path === around && (asks ? (asked === 1 || (asked === 2 && !chromium)) && !left && !since.at(-1)?.draft : !chromium || (asked === 0 && kept(since) && since.at(-1)?.draft === "a draft")), `asked ${asked}; ${events(since)}`);
    });
  }

  await tab("not kept: Back within the document", "/smoke/kept", async (tab) => {
    await tab.page.click("#to-statement");
    await tab.says();
    await tab.follow("#to-kept", "/smoke/kept");
    const out = await driverStep("not kept: sign out in another tab", tab.context.request.post(`${base}/smoke/kept/out`, { headers: { origin: base }, maxRedirects: 0 }));
    const from = (await tab.shown(0, "loaded")).length;
    await tab.page.evaluate(() => void setTimeout(() => window.history.back()));
    await tab.page.waitForFunction(() => document.querySelector("h1")?.textContent === "Statement" && !document.querySelector("[aria-busy]"), null, { timeout: 8000 });
    const said = await tab.page.textContent("main p");
    const since = await tab.shown(from, "kept");
    check("Back within the document asks the server for a page nothing may keep", out.status() === 303 && said === "No one's statement" && !since.some((one) => one.says), `${out.status()} ${said}; ${events(since)}`);
  });
}