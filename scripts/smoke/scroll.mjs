import { base, swapped, engine, skip, check, within, steps, pollFor, cleanUp, driverStep, withCleanup, withContext, withPage, openPage, reportChecksAfter } from "./helpers.mjs";

// Playwright invokes route callbacks independently of the case that installed them.
/** @param {string} name @param {import("@playwright/test").Route} route */
const abortFixture = (name, route) => driverStep(name, route.abort().catch(() => {})).catch(() => {});

export async function scroll(swaps, page, errors, browser, noSwaps) {
  // A filter applied on change (data-keep-place): the page changes under the user, who stays
  // where they were, on the box they checked.
  if (swaps) {
    const entry = await driverStep("scroll filter: read its history entry", page.evaluate(() => navigation.currentEntry.key));
    const size = page.viewportSize();
    await withCleanup(async () => {
      await driverStep("scroll filter: set its viewport", page.setViewportSize({ width: 360, height: 160 }));
      // The user opens both groups of the filter rail (which scrolls on its own), scrolls to the
      // box and checks it. The server draws a group open only when its box is checked.
      const rail = ".news-filter__rail";
      const groups = () => page.$$eval(`${rail} details`, (all) => all.map((d) => /** @type {HTMLDetailsElement} */ (d).open).join());
      await driverStep("scroll filter: open its groups and focus the box", page.evaluate((rail) => {
        for (const group of Array.from(document.querySelectorAll(`${rail} details`))) /** @type {HTMLDetailsElement} */ (group).open = true;
        const box = /** @type {HTMLInputElement} */ (document.querySelector("main input[name=mine]"));
        box.scrollIntoView({ block: "end" });
        box.focus();
      }, rail));
      // Read once the scroll has settled: Firefox rounds a scroll to a fractional place a frame later.
      const before = await driverStep("scroll filter: read settled position",
        page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(scrollY))))));
      const railBefore = await driverStep("scroll filter: read the rail before checking", page.$eval(rail, (r) => r.scrollTop));
      await driverStep("scroll filter: check the box", page.keyboard.press("Space"));
      await driverStep("scroll filter: wait for checked stories", page.waitForFunction(
        () => location.search === "?mine=on" && document.getElementById("stories-title")?.textContent === "Stories about your stocks", null, { timeout: 5000 },
      ));
      const after = await driverStep("scroll filter: sample position and focus", page.evaluate(() => ({
        y: scrollY,
        focused: document.activeElement?.getAttribute("name"),
        checked: /** @type {HTMLInputElement} */ (document.activeElement).checked,
        marker: (/** @type {any} */ (window)).__marker,
      })));
      const railAfter = await driverStep("scroll filter: read the rail after checking", page.$eval(rail, (r) => r.scrollTop));
      check("the rail keeps its own scroll", railBefore > 0 && railAfter === railBefore, `${railBefore} -> ${railAfter}`);
      const checkedGroups = await driverStep("scroll filter: read the checked open groups", groups());
      check("a group the user opened stays open though the server drew it closed", checkedGroups === "true,true", checkedGroups);
      check("a data-keep-place form swaps the page in place", after.marker === 1, JSON.stringify(after));
      check("it keeps the scroll position", before > 0 && after.y === before, `${before} -> ${after.y}`);
      check("focus stays on the control the user changed", after.focused === "mine" && after.checked, JSON.stringify(after));
      await driverStep("scroll filter: focus the checked box", page.evaluate(() => /** @type {HTMLInputElement} */ (document.querySelector("main input[name=mine]")).focus()));
      await driverStep("scroll filter: uncheck the box", page.keyboard.press("Space"));
      await driverStep("scroll filter: wait for unchecked stories", page.waitForFunction(() => location.search === "", null, { timeout: 5000 }));
      const focused = await driverStep("scroll filter: read focus after unchecking", page.evaluate(() => document.activeElement?.getAttribute("name") === "mine" && scrollY > 0));
      check("unchecking applies again, focus still on it", focused);
      const uncheckedGroups = await driverStep("scroll filter: read the unchecked open groups", groups());
      check("the group of the box unchecked stays open, so focus is not lost to the body", uncheckedGroups === "true,true", uncheckedGroups);
      // Clicked from the page, so Playwright does not scroll to the link first.
      await driverStep("scroll filter: follow the plain News link", page.evaluate(() => /** @type {HTMLAnchorElement} */ (document.querySelector(`header a[href="/news"]`)).click()));
      const reachedTop = await pollFor(5000, () => page.evaluate(() => location.search === "" && location.href.endsWith("/news") && scrollY === 0));
      check("a plain link still goes to the top", !!reachedTop);
      // A write that sends the browser back to a place on the page (`News { .. }.at(BriefingId)`,
      // below the fold): the address keeps `#briefing`, the page is fetched again and the form is in
      // view. A second time, when only the `#id` matches the address, the page is still fetched again.
      {
        let loads = 0;
        const onNews = (/** @type {import("@playwright/test").Request} */ r) => r.method() === "GET" && new URL(r.url()).pathname === "/news" && loads++;
        const back = () =>
          driverStep("scroll write: wait for the briefing", page.waitForFunction(() => {
              const form = document.getElementById("briefing");
              const top = form?.getBoundingClientRect().top ?? -1;
              // Layout in fractions of a pixel can leave the top a fraction above the scroll position.
              return location.hash === "#briefing" && !document.querySelector("main[aria-busy]") && scrollY > 0 && top > -1 && top < innerHeight;
            }, null, { timeout: 5000 }).then(() => true, () => false), 5500);
        const thank = () =>
          driverStep("scroll write: submit the briefing form", page.evaluate(() => {
            /** @type {HTMLInputElement} */ (document.querySelector("#briefing [name=email]")).value = "ada@example.com";
            /** @type {HTMLButtonElement} */ (document.querySelector("#briefing button")).click();
          }));
        // The page a write sends the browser to is fetched whole, as a full load reads it, and what
        // the write changed in the layout around <main> is drawn again: here the header, changed on
        // its way so the write has something to change.
        /** @param {URL} url */
        const news = (url) => url.pathname === "/news";
        // What the route changes in the page: the brand in the header, a banner before the header (a run
        // of another length), an attribute of <html>.
        let [banner, frame] = ["", ""];
        // Later checks: the section stylesheet's address made new, so it loads before the page is
        // drawn (`late`); a read-again tag in the page and its navigation answers (`readAgain`); the
        // whole page held back until `slow` settles.
        let [late, readAgain] = [false, false];
        /** @type {((r: import("@playwright/test").Request) => void) | undefined} */
        let onRead;
        /** @type {Promise<unknown> | null} */
        let slow = null;
        // The page's notice marked as not drawn, so the runtime dispatches it (`undrawn`).
        let undrawn = false;
        // The brand the write's page draws in the header.
        let brandNow = "Watchlist, again";
        const readAgainTag = '<noscript data-corten-read-again="1" data-corten-head><meta http-equiv="refresh" content="1"></noscript>';
        // A module preload in the head of the page the write sends the browser to, as the server
        // writes for a handler module's imports: the runtime fetches it when it swaps the page in.
        /** @type {string[]} */
        const probed = [];
        const onProbe = (/** @type {import("@playwright/test").Request} */ r) => void (r.url().endsWith("?swap-preload") && probed.push(r.url()));
        /** @type {{ error: unknown } | undefined} */
        let newsFailure;
        /** @param {import("@playwright/test").Route} route */
        const newsResponse = async (route) => {
          const nav = swapped(route.request());
          if (route.request().method() !== "GET" || nav) return route.fallback();
          // Fetched uncompressed: Playwright does not decode zstd, which Firefox asks for.
          const res = await driverStep("scroll write: fetch the News response", route.fetch({ headers: { ...route.request().headers(), "accept-encoding": "identity" }, timeout: 5000 }));
          const headers = res.headers();
          delete headers["content-encoding"];
          delete headers["content-length"];
          let body = await driverStep("scroll write: read the News response", res.text());
          if (readAgain) body = body.replace("</title>", `</title>${readAgainTag}`);
          if (undrawn && headers["corten-notice"]) {
            const notice = new URLSearchParams(headers["corten-notice"]);
            notice.delete("d");
            headers["corten-notice"] = notice.toString();
          }
          // A layout whose <title> is not first in its head (#680): the reads again compare the same.
          if (readAgain && !nav) body = body.replace(/(<title>[^<]*<\/title>)([\s\S]*?)(<\/head>)/, "$2$1$3");
          if (!nav) {
            body = body
              .replace(">Watchlist</span>", `>${brandNow}</span>`)
              .replace("<header", `${banner}<header`)
              .replace("<html", `<html${frame}`)
              // After the import map, as the server writes its preloads: a module fetched before it
              // would leave "corten" unmapped on a full load of this answer (a back navigation).
              .replace("</head>", `<link rel="modulepreload" href="${/<meta name="corten-scripts" content="([^"]+)">/.exec(body)?.[1]}live_prices.js?swap-preload"></head>`);
            if (late) body = body.replace(/<link\b[^>]*\bdata-corten-style\b[^>]*>/, (tag) => tag.replace(/href="([^"]+)"/, 'href="$1?late=1"'));
            if (slow) await slow;
          }
          await driverStep("scroll write: deliver the News response", route.fulfill({ status: res.status(), headers, body }).catch(() => {}));
        };
        /** @param {import("@playwright/test").Route} route */
        const drawNews = async (route) => {
          try {
            await newsResponse(route);
          } catch (error) {
            newsFailure ??= { error };
            await abortFixture("scroll write: abort the refused News response", route);
          }
        };
        await withCleanup(async () => {
          page.on("request", onNews);
          page.on("request", onProbe);
          await driverStep("scroll write: watch its notices", page.evaluate(() => {
            const w = /** @type {any} */ (window);
            w.__notices = 0;
            w.__scrollNotice = () => w.__notices++;
            document.addEventListener("corten:notice", w.__scrollNotice);
          }));
          await driverStep("scroll write: install the News route", page.route(news, drawNews));
          // Something a script put beside <main> is not the layout's, and stays.
          await driverStep("scroll write: add the extension fixture", page.evaluate(() => document.body.append(Object.assign(document.createElement("div"), { id: "extension" }))));
          await thank();
          const first = await back();
          check("a redirect to a place keeps its #id and scrolls to it", first && loads === 1, `${await driverStep("scroll write: read the redirect position", page.evaluate(() => [location.href, scrollY]))} loads ${loads}`);
          // Scrolled by the browser's scroll to the fragment, which makes the place the page's target.
          const target = () => driverStep("scroll write: read the fragment target", page.evaluate(() => document.querySelector(":target")?.id ?? null));
          check("the place a write's redirect names matches :target", (await target()) === "briefing", `${await target()}`);
          const heading = () => driverStep("scroll write: read the layout header", page.evaluate(() => document.querySelector("header span")?.textContent));
          const sameDocument = () => driverStep("scroll write: read the document mark", page.evaluate(() => (/** @type {any} */ (window)).__marker === 1));
          const notice = () => driverStep("scroll write: read the notice", page.evaluate(() => document.querySelector("#briefing [role=status]")?.textContent ?? ""));
          const noticeEvents = () => driverStep("scroll write: read the notice count", page.evaluate(() => (/** @type {any} */ (window)).__notices));
          const brand = await heading();
          check("a write's page draws the layout again, in the same document", brand === "Watchlist, again" && (await sameDocument()), brand ?? "");
          check("a write's page fetches the module preloads in its head", probed.length > 0, probed.join());
          check("what a script put beside <main> stays", await driverStep("scroll write: check the extension fixture", page.evaluate(() => !!document.getElementById("extension"))));
          // The write's notice (`req.redirect_with_notice`): the page draws it, so the runtime does
          // not hand it on too, the address carries nothing for it, and it is gone once read.
          const notices = ["the page it redirected to says what the write did", "a notice the page drew is not dispatched as well", "the notice is said once"];
          if (engine !== "webkit") {
            const said = await notice();
            check(notices[0], said === "You're on the list for the morning briefing." && new URL(page.url()).search === "", `${said} ${page.url()}`);
            check(notices[1], (await noticeEvents()) === 0);
          } else for (const name of notices) skip(name, "Playwright's WebKit never sends a Secure cookie back over http");
          // The same header again: the element stays as it is, not replaced.
          await driverStep("scroll write: mark the existing header", page.evaluate(() => {
            scrollTo(0, 0);
            (/** @type {any} */ (document.querySelector("header"))).__same = 1;
          }));
          await thank();
          const second = await back();
          check("the same place again fetches the page again", second && loads === 2, `loads ${loads}`);
          // Firefox's scroll to the fragment sets `:target` only the first time in a document.
          if (engine === "firefox") skip("the same place again matches :target", "Firefox's NavigateEvent.scroll() sets it only for a document's first #fragment");
          else check("the same place again matches :target", (await target()) === "briefing", `${await target()}`);
          check("both kept the document", await sameDocument());
          check("a layout element the write did not change stays the same element", await driverStep("scroll write: read the header mark", page.evaluate(() => (/** @type {any} */ (document.querySelector("header"))).__same === 1)));
          // A patch inside the header (a cart count) changes it from what the server drew, so the next
          // write's page draws it again even when that page's header is the one drawn before.
          await driverStep("scroll write: patch the header before submitting", page.evaluate(async () => {
            scrollTo(0, 0);
            const brand = /** @type {HTMLElement} */ (document.querySelector("header span"));
            brand.id = "smoke-brand";
            const corten = /** @type {typeof import("../crates/corten/js/corten.js")} */ (await import(/** @type {string} */ ("corten")));
            await corten.patch(__html('<span id="smoke-brand">Patched</span>'));
          }));
          await thank();
          const patchedHeading = await back();
          const redrawn = await heading();
          check("a layout element a patch changed is drawn again by the next write", patchedHeading && redrawn === "Watchlist, again", redrawn ?? "");
          // A notice the page did not draw is the runtime's `corten:notice` on the document, which an
          // element's on:document:corten:notice hears (here one beside <main>, which stays).
          const heardName = "on:document:corten:notice runs for a notice the page did not draw";
          if (engine !== "webkit") {
            await driverStep("scroll write: install the undrawn-notice fixture", page.evaluate(() => {
              scrollTo(0, 0);
              const host = document.createElement("div");
              host.id = "notice-heard";
              host.innerHTML = __html('<p hidden data-on="document.corten:notice:watch_form.failed($t)"></p>');
              document.body.append(host);
            }));
            undrawn = true;
            await thank();
            const reachedNotice = await back();
            undrawn = false;
            const heard = await driverStep("scroll write: read the undrawn notice", page.evaluate(() => {
              const shown = document.querySelector("#notice-heard p")?.hasAttribute("hidden") === false;
              document.getElementById("notice-heard")?.remove();
              // Counted from here on by the checks that a drawn notice is not dispatched.
              (/** @type {any} */ (window)).__notices = 0;
              return shown;
            }));
            check(heardName, reachedNotice && heard);
          } else skip(heardName, "Playwright's WebKit never sends a Secure cookie back over http");
          // Pages require Trusted Types, so markup a script builds from a string is refused, by the
          // runtime's patch as by any other sink: what the runtime fetched is all its policy lets in.
          {
            const logged = errors.length;
            // Firefox logs the refusal after the call has thrown: wait for it before leaving it out.
            const said = driverStep("scroll write: wait for the Trusted Types console report", page.waitForEvent("console", { predicate: (m) => /trusted/i.test(m.text()), timeout: 3000 }).catch(() => {}), 3500);
            const refused = await Promise.all([driverStep("scroll write: test the refused patch", page.evaluate(async () => {
              // Deliberately bypass patch's TrustedHTML type to exercise the browser's refusal too.
              const corten = /** @type {{ patch: (html: string) => Promise<void> }} */ (await import(/** @type {string} */ ("corten")));
              const brand = /** @type {HTMLElement} */ (document.querySelector("header span"));
              brand.id = "smoke-brand";
              const outcome = await corten.patch('<span id="smoke-brand">From a string</span>').then(() => "applied", (/** @type {unknown} */ e) => (e instanceof TypeError ? "refused" : String(e)));
              brand.removeAttribute("id");
              return [outcome, brand.textContent];
            })), said]).then(([answer]) => answer);
            check("a script's string is refused by the runtime's patch", refused[0] === "refused" && refused[1] === "Watchlist, again", refused.join(", "));
            errors.splice(logged, errors.length, ...errors.slice(logged).filter((e) => !/TrustedHTML|Trusted Type|trusted-types/i.test(e)));
          }
          // A patch that lands after the write's page came and before it is drawn (here while the
          // stylesheet it links loads) is newer than the page: the element keeps it.
          {
            const lateStyle = (/** @type {URL} */ url) => url.searchParams.has("late");
            /** @type {PromiseWithResolvers<{ ok: true } | { ok: false, error: unknown }>} */
            const style = Promise.withResolvers();
            const holdStyle = async (/** @type {import("@playwright/test").Route} */ route) => {
              try {
                await driverStep("scroll write: patch while the stylesheet is held", page.evaluate(async () => {
                  const corten = /** @type {typeof import("../crates/corten/js/corten.js")} */ (await import(/** @type {string} */ ("corten")));
                  await corten.patch(__html('<span id="smoke-brand">Late</span>'));
                }));
                const url = new URL(route.request().url());
                url.searchParams.delete("late");
                const response = await driverStep("scroll write: fetch the held stylesheet", route.fetch({ url: url.href, timeout: 5000 }));
                await driverStep("scroll write: deliver the held stylesheet", route.fulfill({ response }));
                style.resolve({ ok: true });
              } catch (error) {
                await abortFixture("scroll write: abort the held stylesheet", route);
                style.resolve({ ok: false, error });
              }
            };
            await withCleanup(async () => {
              await driverStep("scroll write: install the held stylesheet route", page.route(lateStyle, holdStyle));
              await driverStep("scroll write: mark the header before pressing", page.evaluate(() => {
                scrollTo(0, 0);
                /** @type {HTMLElement} */ (document.querySelector("header span")).id = "smoke-brand";
              }));
              // The write's page draws another header, which the patch is newer than.
              [late, brandNow] = [true, "Watchlist, late"];
              await thank();
              const [reached, servedStyle] = await Promise.all([
                back(),
                driverStep("scroll write: wait for the held stylesheet fixture", style.promise, 25_000),
              ]);
              if (!servedStyle.ok) throw servedStyle.error;
              const kept = await heading();
              check("a patch that lands while the write's page is drawn is kept", reached && kept === "Late", `back ${reached}, patched true, ${kept}`);
            }, async () => {
              [late, brandNow] = [false, "Watchlist, again"];
              await driverStep("scroll write: remove the held stylesheet route", page.unroute(lateStyle, holdStyle));
            });
          }
          // A page the write sent the browser to that reads itself again (ReadAgain) reads the whole
          // page, as a browser without JavaScript does: a read with nothing new leaves the page as it
          // is, with what the user typed, and one whose layout changed draws it (#690).
          {
            /** @param {import("@playwright/test").Request} r */
            const wholeRead = (r) => news(new URL(r.url())) && r.method() === "GET" && !swapped(r);
            let reads = 0;
            /** The notice each read again sent back. @type {(string | undefined)[]} */
            const sentBack = [];
            onRead = (r) => {
              if (!wholeRead(r)) return;
              reads++;
              sentBack.push(r.headers()["corten-notice"]);
            };
            page.on("request", onRead);
            readAgain = true;
            await driverStep("scroll write: reset scroll before the read-again submit", page.evaluate(() => scrollTo(0, 0)));
            await thank();
            const reachedRead = await back();
            if (!reachedRead) throw new Error("scroll write: the read-again redirect did not reach the briefing");
            await driverStep("scroll write: type while the page will be read again", page.evaluate(() => {
              (/** @type {any} */ (document.querySelector("main")?.firstElementChild)).__same = 1;
              /** @type {HTMLInputElement} */ (document.querySelector("#briefing [name=email]")).value = "typed@example.com";
            }));
            await driverStep("scroll write: wait for the read-again tag", page.waitForFunction(() => document.head.querySelector("noscript[data-corten-read-again]"), null, { timeout: 5000 }), 5500);
            const read = await driverStep("scroll write: wait for a full read-again response", page.waitForEvent("requestfinished", { predicate: wholeRead, timeout: 5000 }).then(() => true, () => false), 5500);
            await driverStep("scroll write: let the read-again paint settle", page.waitForTimeout(300));
            const stayed = await driverStep("scroll write: read preserved input and layout", page.evaluate(() => ({
              same: (/** @type {any} */ (document.querySelector("main")?.firstElementChild))?.__same === 1,
              typed: /** @type {HTMLInputElement | null} */ (document.querySelector("#briefing [name=email]"))?.value,
            })));
            check("a write's page read again with nothing new stays as it is", read && stayed.same && stayed.typed === "typed@example.com", `read ${read} ${JSON.stringify(stayed)}`);
            // The write's notice the page drew is sent back with the read, which draws it again, so it
            // stays on the page (#641).
            const keptNotice = "a write's page read again keeps the notice it drew";
            if (engine !== "webkit") {
              const said = await notice();
              const text = "You're on the list for the morning briefing.";
              const asked = sentBack.at(-1) === new URLSearchParams({ p: "/news", m: text }).toString();
              check(keptNotice, said === text && asked && (await noticeEvents()) === 0, `${said} ${JSON.stringify(sentBack)}`);
            } else skip(keptNotice, "Playwright's WebKit never sends a Secure cookie back over http");
            // What the layout could not read yet when the write's page came (a cart count) is drawn
            // when a read again finds it, keeping what the user typed.
            brandNow = "Watchlist, read";
            const counted = await driverStep("scroll write: wait for the layout from read-again", page
              .waitForFunction(() => document.querySelector("header span")?.textContent === "Watchlist, read", null, { timeout: 5000 })
              .then(() => true, () => false), 5500);
            const typed = await driverStep("scroll write: read the input after the layout changed", page.evaluate(() => /** @type {HTMLInputElement | null} */ (document.querySelector("#briefing [name=email]"))?.value));
            check("a write's page read again draws what changed in its layout", counted && typed === "typed@example.com" && (await sameDocument()), `${counted} ${typed}`);
            brandNow = "Watchlist, again";
            // The next answer has no read-again tag: it differs, is swapped in, and the reads stop.
            readAgain = false;
            const gone = await driverStep("scroll write: wait for the read-again tag to go", page
              .waitForFunction(() => !document.head.querySelector("noscript[data-corten-read-again]"), null, { timeout: 5000 })
              .then(() => true, () => false), 5500);
            const settled = reads;
            await driverStep("scroll write: check for an unexpected extra read", page.waitForTimeout(1500));
            page.off("request", onRead);
            onRead = undefined;
            check("reading again stops once the page no longer asks", gone && reads === settled, `tag gone ${gone}, ${reads - settled} more reads`);
          }
          // A navigation the user starts before the write's page comes reads the whole page, so what
          // the write changed in the layout is drawn there too. The write's page is held until that
          // navigation's request is out, so the navigation starts first however slowly it comes (#2014).
          // The case requires the write's request, then the navigation's request, read whole, and the
          // Stocks page drawn in the same document (its title, and its watch form in <main>, which the
          // runtime puts there after the title), each within 5 s (a result after them failing). Each press
          // and the wait for the request it sends share those 5 s, so a press that stalls fails the case
          // too. A case without one fails and does no more work on its page: the next case starts from
          // the News page it left, gone back to by its history entry within 10 s: from a page that has
          // loaded, to a News page that has loaded, which may load in full on the way (a read of the page
          // that fails while it loads is not yet an answer). A case that stops before its first press has
          // not left the News page and does not go back. A page that does not get back in that time stops
          // the smoke, once the route and the listeners are removed.
          {
            const name = "a navigation started before a write's page comes reads the whole page";
            /** @type {string[]} */
            const asked = [];
            const stocks = (/** @type {import("@playwright/test").Request} */ r) => r.method() === "GET" && new URL(r.url()).pathname === "/";
            const onStocks = (/** @type {import("@playwright/test").Request} */ r) => stocks(r) && asked.push(swapped(r) ? r.headers()["corten"] : "whole");
            /**
             * Presses with `press` and waits for the request it sends, both within 5 s: the request, or
             * why the case stops (a press that threw says so, whether or not its request went).
             * @param {string} what @param {(r: import("@playwright/test").Request) => boolean} sent @param {() => Promise<unknown>} press
             */
            const pressFor = async (what, sent, press) => {
              /** @type {import("@playwright/test").Request | null} */
              let got = null;
              /** How the press ended: null while it runs, "" once it returned, or why it threw. @type {string | null} */
              let pressed = null;
              await within(
                5000,
                `the press that asked for ${what} and its request not done within 5 s`,
                Promise.all([
                  page.waitForRequest(sent, { timeout: 5000 }).then((r) => (got = r)),
                  press().then(
                    () => (pressed = ""),
                    (error) => {
                      pressed = `the press that asked for ${what} threw: ${(error instanceof Error ? error.message.split("\n")[0] : String(error)) || "no message"}`;
                      throw error;
                    },
                  ),
                ]),
              ).catch(() => {});
              if (pressed) return pressed;
              if (!got) return `no request for ${what} within 5 s`;
              return pressed === "" ? got : `the press that asked for ${what} did not return within 5 s`;
            };
            let release = () => {};
            /** Where the case stopped, if it did. */
            let stopped = "";
            /** The News page's history entry, which the next case starts from. @type {string | null} */
            let left = null;
            /** Whether a press was made: before the first, the page has not left the News page. */
            let began = false;
            // The listener and the hold go however the case ends.
            page.on("request", onStocks);
            try {
              try {
                slow = new Promise((resolve) => (release = () => resolve(undefined)));
                left = await within(
                  5000,
                  "the News page's history entry not read within 5 s",
                  page.evaluate(() => (scrollTo(0, 0), navigation.currentEntry?.key ?? "")),
                );
                began = true;
                const wrote = await pressFor("the write's page", (r) => news(new URL(r.url())) && !swapped(r), thank);
                if (typeof wrote === "string") stopped = wrote;
                else {
                  asked.length = 0;
                  const navigated = await pressFor("the Stocks page", stocks, () =>
                    page.evaluate(() => /** @type {HTMLAnchorElement} */ (document.querySelector('header a[href="/"]')).click()),
                  );
                  if (typeof navigated === "string") stopped = navigated;
                  else if (swapped(navigated) || asked[0] !== "whole") stopped = `the Stocks page asked for as ${asked.join() || "nothing"}, not whole`;
                }
              } catch (error) {
                stopped ||= error instanceof Error && error.message ? error.message.split("\n")[0] : "the case's setup failed";
              } finally {
                slow = null;
                release();
              }
              if (
                !stopped &&
                !(await pollFor(5000, () =>
                  page.evaluate(() => document.title === "Stocks | Watchlist" && !!document.querySelector("main #watch-form") && (/** @type {any} */ (window)).__marker === 1),
                ))
              )
                stopped = "the Stocks page not drawn in the same document within 5 s";
            } finally {
              page.off("request", onStocks);
            }
            check(name, !stopped, stopped || `asked ${asked.join()}`);
            // Back to the News page, in 10 s: by its entry after a failure, by its link after a pass, and
            // not at all when the case stopped before its first press, as the page never left it.
            const back = steps(10_000, "not back on the News page within 10 s");
            /**
             * A read of the page for `back.poll`: one that fails, or takes over 2 s, while a page loads
             * is not yet an answer, and the 10 s still bound them all.
             * @param {() => boolean} probe
             */
            const read = (probe) => within(2000, "the page not read within 2 s", page.evaluate(probe)).catch(() => false);
            const atNews =
              !began ||
              (await (async () => {
                if (stopped) {
                  if (!left) return back.end("the News page's history entry was not read");
                  const entry = left;
                  // From a page that has loaded, as the runtime handles navigations only then: a Stocks
                  // page loaded in full and gone back from while it still loads keeps its own content at
                  // the News page's address. The traverse is started, not awaited, as the poll below says
                  // whether the page got back, and a read made as its document goes is lost with it,
                  // which is not a failure.
                  await back.poll(() => read(() => document.readyState === "complete"));
                  await back.step(() =>
                    page
                      .evaluate((key) => {
                        const { committed, finished } = navigation.traverseTo(key);
                        committed.catch(() => {});
                        finished.catch(() => {});
                      }, entry)
                      .catch((error) => {
                        if (!(error instanceof Error && error.message.includes("Execution context was destroyed"))) throw error;
                      }),
                  );
                } else await back.step(() => page.evaluate(() => /** @type {HTMLAnchorElement} */ (document.querySelector('header a[href="/news"]')).click()));
                // Loaded too, after a way back that loads it in full: the next case's write is the runtime's.
                return back.poll(() => read(() => document.readyState === "complete" && document.title === "News | Watchlist" && !!document.getElementById("briefing")));
              })().then(
                () => true,
                () => false,
              ));
            if (!atNews) throw new Error(`${name}: ${back.over}, so the cases after it cannot run`);
          }
          // More elements around <main>, or another attribute on an element around it: the page loads in
          // full, as the server draws it.
          for (const [name, change] of /** @type {const} */ ([
            ["a write's page with more elements around <main> loads in full", () => (banner = '<p id="banner">Closed Monday</p>')],
            ["a write's page whose <html> differs loads in full", () => (frame = ' data-theme="dark"')],
          ])) {
            change();
            await driverStep("scroll write: mark the document before the full load", page.evaluate(() => {
              scrollTo(0, 0);
              (/** @type {any} */ (window)).__marker = 4;
            }));
            await thank();
            await driverStep("scroll write: wait for a new document", page.waitForFunction(() => (/** @type {any} */ (window)).__marker === undefined && document.getElementById("briefing"), null, { timeout: 10_000 }), 10_500);
            // The full load's runtime listens only once the document has loaded: a form sent before
            // that posts natively, and the page its redirect lands on is not the one this route draws.
            await driverStep("scroll write: wait for the new document to load", page.waitForLoadState("load", { timeout: 10_000 }), 10_500);
            const drawnNow = await driverStep("scroll write: read the newly loaded document", page.evaluate(() => ({ marker: (/** @type {any} */ (window)).__marker, banner: !!document.getElementById("banner"), theme: document.documentElement.getAttribute("data-theme") })));
            check(name, drawnNow.marker === undefined && drawnNow.banner && (frame === "" || drawnNow.theme === "dark"), JSON.stringify(drawnNow));
          }
        }, () => cleanUp(
          () => { if (newsFailure) throw newsFailure.error; },
          () => page.off("request", onNews),
          () => page.off("request", onProbe),
          () => { if (onRead) page.off("request", onRead); },
          () => driverStep("scroll write: remove the News route", page.unroute(news, drawNews)),
          () => driverStep("scroll write: remove its page fixtures", page.evaluate(() => {
            const w = /** @type {any} */ (window);
            if (w.__scrollNotice) document.removeEventListener("corten:notice", w.__scrollNotice);
            delete w.__scrollNotice;
            delete w.__notices;
            for (const id of ["extension", "notice-heard"]) document.getElementById(id)?.remove();
          })),
        ));
        // After the loads are counted: the page that drew the notice removed it.
        if (engine !== "webkit") check("the notice is said once", !(await driverStep("scroll write: read the page after consuming the notice", page.evaluate(async () => (await (await fetch("/news")).text()).includes("on the list")))));
        // A browser extension that marks <html> and adds to <head> before the runtime starts (a
        // dark-mode extension) is in the frame the first write's page is compared with: the write
        // still swaps its page into the same document, with one request.
        const extensionCheck = "a write on a page a script and an extension marked before the runtime started keeps the document and the marks";
        if (engine !== "webkit") {
          await reportChecksAfter((record) => withPage(browser, "scroll extension", async (marked) => {
            await driverStep("scroll extension: install its init script", marked.addInitScript(() => {
              new MutationObserver((_, seen) => {
                if (!document.head) return;
                document.documentElement.setAttribute("data-darkreader-scheme", "dark");
                // A blocking theme script's choice, which no page the server writes carries.
                document.documentElement.setAttribute("data-theme", "dark");
                document.head.append(Object.assign(document.createElement("style"), { className: "darkreader" }));
                seen.disconnect();
              }).observe(document, { childList: true, subtree: true });
            }));
            await driverStep("scroll extension: open News", marked.goto(`${base}/news`, { timeout: 10_000 }), 10_000);
            let documents = 0;
            marked.on("request", (r) => r.resourceType() === "document" && documents++);
            await driverStep("scroll extension: submit the briefing form", marked.evaluate(() => {
              (/** @type {any} */ (window)).__marker = 1;
              /** @type {HTMLInputElement} */ (document.querySelector("#briefing [name=email]")).value = "ada@example.com";
              /** @type {HTMLButtonElement} */ (document.querySelector("#briefing button")).click();
            }));
            const said = await pollFor(5000, () => marked.evaluate(() => document.querySelector("#briefing [role=status]")?.textContent === "You're on the list for the morning briefing."));
            const kept = await driverStep("scroll extension: read the document mark", marked.evaluate(() => (/** @type {any} */ (window)).__marker === 1));
            // What the script and the extension put there before the runtime started is still there.
            const marks = await driverStep("scroll extension: read the extension marks", marked.evaluate(() => ({
              theme: document.documentElement.getAttribute("data-theme"),
              scheme: document.documentElement.getAttribute("data-darkreader-scheme"),
              style: !!document.head.querySelector("style.darkreader"),
            })));
            const stays = marks.theme === "dark" && marks.scheme === "dark" && marks.style;
            record(extensionCheck, !!said && kept && stays && documents === 0, `said ${!!said}, kept ${kept}, marks ${JSON.stringify(marks)}, document requests ${documents}`);
          }));
        } else skip(extensionCheck, "no Navigation API: navigations are full page loads");
      }
    }, async () => {
      if (size) await driverStep("scroll filter: restore its viewport", page.setViewportSize(size));
    });
    // Back over the entries this added (checked, unchecked, the link, the place, and each write's
    // page) to the news page the watchlist led to, by its key rather than a count.
    const history = steps(10_000, "scroll filter: return to the original News entry within 10 s");
    await history.step(() => page.evaluate((key) => {
      const { committed, finished } = navigation.traverseTo(key);
      committed.catch(() => {});
      return finished.catch(() => {});
    }, entry).catch((error) => {
      // A cross-document traversal can destroy the JS context before it reports finished.
      if (!(error instanceof Error && error.message.includes("Execution context was destroyed"))) throw error;
    }));
    await history.poll(() => page.evaluate((key) => document.readyState === "complete" && navigation.currentEntry.key === key && !document.querySelector("main[aria-busy]"), entry).catch(() => false));
  } else {
    for (const name of [
      "a data-keep-place form swaps the page in place",
      "it keeps the scroll position",
      "focus stays on the control the user changed",
      "the rail keeps its own scroll",
      "a group the user opened stays open though the server drew it closed",
    ])
      skip(name, noSwaps);
  }
  // The rail scrolled in the same frame as the change, so the swap lands before the `scroll` event
  // that would name it (a slow machine, or a control focus scrolled into view): it keeps its scroll
  // all the same. In a page of its own, so this page's history stays as it is.
  if (swaps) {
    await reportChecksAfter((record) => withContext(browser, "scroll in the same frame", async (context) => {
      const quick = await openPage(context, "scroll in the same frame");
      await driverStep("scroll in the same frame: open News", quick.goto(`${base}/news`, { timeout: 10_000 }), 10_000);
      const top = await driverStep("scroll in the same frame: focus and check the box", quick.evaluate(() => {
        const rail = /** @type {Element} */ (document.querySelector(".news-filter__rail"));
        for (const group of Array.from(rail.querySelectorAll("details"))) /** @type {HTMLDetailsElement} */ (group).open = true;
        const box = /** @type {HTMLInputElement} */ (document.querySelector("main input[name=mine]"));
        box.scrollIntoView({ block: "end" });
        box.focus();
        box.click();
        return rail.scrollTop;
      }));
      const ready = await pollFor(5000, () => quick.evaluate(() =>
        location.search === "?mine=on" && document.getElementById("stories-title")?.textContent === "Stories about your stocks"));
      const after = await driverStep("scroll in the same frame: read position after the swap", quick.$eval(".news-filter__rail", (r) => r.scrollTop));
      record("the rail keeps a scroll made in the same frame as the change", !!ready && top > 0 && after === top, `${top} -> ${after}${ready ? "" : ", the checked stories did not draw within 5 s"}`);
    }, { viewport: { width: 360, height: 160 } }));
  } else skip("the rail keeps a scroll made in the same frame as the change", noSwaps);
}
