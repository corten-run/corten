import { steady } from "../steady.mjs";
import { base, check, driverStep, skip, withContext, withCleanup, openPage } from "./helpers.mjs";

/** What a statement says (`/smoke/kept`, `statement_of`). */
const SAID = "1,234.56";
/**
 * One thing a document of the tab showed: which document, what happened (`new` or `kept`, a
 * `pageshow` of either kind; `visible`; `now`, a change), whether it says the statement anywhere, what
 * is typed in its field, the id of what has focus, and why Chromium had not kept a new one.
 * @typedef {{ doc: string, event: string, path: string, says: boolean, draft: string, focus: string, why?: string }} Shown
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
  if (type.name() === "webkit" || !signsIn) return skip("an answer nothing may keep is not shown again", "Playwright's WebKit keeps no document");
  const keeping = steady(await type.launch(
    type.name() === "chromium"
      ? { channel: "chromium", ignoreDefaultArgs: ["--disable-back-forward-cache"] }
      : { firefoxUserPrefs: { "browser.sessionhistory.max_total_viewers": 4, "fission.bfcacheInParent": true } },
  ));
  await withCleanup(() => cases(keeping, type.name() === "chromium"), () => keeping.close());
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
        const says = document.documentElement?.outerHTML.includes(SAID) ?? false;
        const draft = document.querySelector("textarea")?.value ?? "";
        const focus = document.activeElement?.id ?? "";
        const now = `${location.pathname} ${says} ${draft} ${focus}`;
        if (event === "now" && now === last) return;
        last = now;
        const all = JSON.parse(localStorage.getItem("shown") ?? "[]");
        // Why Chromium loaded a document it could have kept.
        const why = event === "new" ? /** @type {any} */ (performance.getEntriesByType("navigation")[0])?.notRestoredReasons?.reasons?.map((/** @type {any} */ one) => one.reason).join() : "";
        localStorage.setItem("shown", JSON.stringify([...all, { doc, event, path: location.pathname, says, draft, focus, why }]));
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
  const events = (/** @type {Shown[]} */ all) => all.map((one) => `${one.event} ${one.path}${one.says ? " says it" : ""}${one.draft && ` "${one.draft}"`}${one.focus && ` at ${one.focus}`}${one.why ? ` (${one.why})` : ""}`).join(", ");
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
  for (const [what, path, signsOut] of /** @type {const} */ ([
    ["a sign-out where the layout streams for the visitor", "/smoke/kept?live=true", true],
    ["a sign-out where the layout streams nothing", "/smoke/kept", true],
    ["a link", "/smoke/kept", false],
  ])) {
    await tab(`not kept: ${what} to a page in another layout`, path, async (tab) => {
      await tab.page.evaluate(() => {
        /** @type {HTMLFormElement} */ (document.querySelector('form[action$="/in-main"]')).action = "/smoke/guest/write/out-to-everyone";
        /** @type {HTMLAnchorElement} */ (document.querySelector("#to-kept")).href = "/smoke/guest/everyone";
      });
      await tab.page.fill("textarea", "a draft");
      const from = await tab.leaveAndBack(signsOut ? 'main button:text-is("in-main")' : "#to-kept");
      const since = await tab.shown(from, signsOut || !chromium ? "loaded" : "kept");
      const last = since.at(-1);
      const loaded = since.some((one) => one.event === "new" && one.path === "/smoke/kept");
      // Firefox loads both again, and puts what was typed back itself.
      const left = since.some((one) => (one.event === "visible" || one.event === "kept") && one.draft);
      check(`Back after ${what} to a page in another layout ${signsOut ? "asks the server for the page left" : "shows the page as it was left"}`,
        last?.path === "/smoke/kept" && (signsOut ? loaded && !left : (kept(since) || !chromium) && last.draft === "a draft"), events(since));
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
      const since = await tab.shown(await tab.leaveAndBack('main a[href="/smoke/kept"]'), asks || !chromium ? "loaded" : "kept");
      const left = since.some((one) => (one.event === "visible" || one.event === "kept") && one.draft);
      check(`Back to a page drawn after ${what}, from a page in another layout, ${asks ? "asks the server for it" : "shows it as it was left"}`,
        since.at(-1)?.path === around && (asks ? !left && since.some((one) => one.event === "new") : !chromium || (kept(since) && since.at(-1)?.draft === "a draft")), events(since));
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