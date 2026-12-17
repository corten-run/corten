import { errors as playwrightErrors } from "@playwright/test";
import { base, shadowing, skip, check, within, steps, pollFor, cleanUp, deliverFixture, driverStep, watchRoute, withCleanup, reportChecksAfter, withPage } from "./helpers.mjs";
import { liveRegion } from "./live-region.mjs";

/** Capture the document's slot before allowing the read. A new message element means the
 * patch drew even if its tag did not, so a misplaced or missing replacement gets reported. */
export function captureAlertsDraw() {
  const selector = "main template[data-corten-read-again][data-from]";
  const tag = document.querySelector(selector);
  const parent = tag?.parentNode;
  if (!tag || !parent) throw new Error("missing original alerts ReadAgain tag");
  const slot = Array.from(parent.childNodes).indexOf(tag);
  const message = document.getElementById("alert-status");
  return () => {
    const drawn = document.getElementById("alert-status");
    if (!drawn || drawn === message) return false;
    const tags = Array.from(document.querySelectorAll(selector));
    return {
      status: drawn.textContent,
      tags: tags.map((t) => new URL(/** @type {string} */ (t.getAttribute("data-from")), location.href).href),
      pageTagGone: !tag.isConnected,
      sameSlot: tags.length === 1 && parent.childNodes[slot] === tags[0],
    };
  };
}

/** @param {ReturnType<ReturnType<typeof captureAlertsDraw>>} draw @param {string} url */
export const askingInPlace = (draw, url) =>
  !!draw && draw.status === "Saving..." && draw.tags.length === 1 && draw.tags[0] === url && draw.pageTagGone && draw.sameSlot;

/** Only the document and first part get the still-saving fixture. Playwright calls route
 * handlers outside the test body: settle them here, even when a gate opens during teardown. */
export function alertsReadFixture(/** @type {string} */ url) {
  const first = Promise.withResolvers();
  const next = Promise.withResolvers();
  const active = new Set();
  let partRead = false, closing = false;
  const fixture = new URL(url);
  fixture.pathname = "/smoke/alerts/saving";
  const parts = [], whole = new Set();
  let opening = false, initial, retry;
  const onPart = (/** @type {import("@playwright/test").Request} */ r) => {
    if (r.method() !== "GET") return;
    const target = new URL(r.url());
    if (target.origin !== fixture.origin || target.pathname !== "/alerts") return;
    if (r.headers()["corten"] === "action") parts.push(r.url());
    else {
      whole.add(r);
      // Mark only the explicit main-frame goto. A reload can inherit its Referer, so give
      // the retry a slot only after the first attempt failed, not just while goto is pending.
      if (opening && r.url() === url && r.headers().referer === fixture.href && r.isNavigationRequest() && !r.frame().parentFrame()) {
        if (!initial) initial = r;
        else if (initial.failure()) retry ??= r;
      }
    }
  };
  const failures = [];
  const serve = async (/** @type {import("@playwright/test").Route} */ route, abort) => {
    if (closing) return abort();
    const request = route.request();
    if (request.method() !== "GET") return route.fallback();
    if (request.headers()["corten"] === "action") {
      if (partRead) {
        await next.promise;
        return closing ? abort() : route.fallback();
      }
      partRead = true;
      await first.promise;
      if (closing) return abort();
    } else if (request !== initial && request !== retry) return route.fallback();
    const response = await route.fetch({
      url: fixture.href, headers: { ...request.headers(), "accept-encoding": "identity" }, timeout: 6000,
    });
    await cleanUp(() => closing ? abort() : route.fulfill({ response }), () => driverStep("alertsReadFixture: serve: dispose", response.dispose()));
  };
  const saving = (route) => {
    let aborting = false;
    const abort = () => {
      aborting = true;
      return route.abort();
    };
    const work = serve(route, abort).catch(async (error) => {
      failures.push(error);
      // A failed fetch still owns an unanswered browser request. If already handled or closed,
      // abort can reject too; the route's first error is the one this case must report.
      if (!aborting) await route.abort().catch(() => {});
    });
    active.add(work);
    return work.finally(() => active.delete(work));
  };
  return {
    first, next, saving, parts, whole, onPart,
    // The first part asks again; its follow-up is terminal. Count even a read aborted by close().
    stopped: () => parts.length === 2 && parts.every(part => part === url) && whole.size === 0,
    async goto(page) {
      opening = true;
      try {
        const response = await page.goto(url, { referer: fixture.href });
        const arrived = response?.request();
        if (!arrived || (arrived !== initial && arrived !== retry)) throw new Error("alerts goto did not return its explicit document");
        whole.delete(arrived);
        if (arrived === retry) whole.delete(initial);
      } finally {
        opening = false;
      }
    },
    async close(page) {
      closing = true;
      first.resolve();
      next.resolve();
      await cleanUp(
        () => within(3000, "unroute the first alerts part", page.unroute(url, saving)),
        () => within(3000, "drain the alerts route callbacks", Promise.all(active)),
        () => { if (failures.length) throw failures[0]; },
      );
    },
  };
}

/** Read a whole page, not its parts. @param {import("@playwright/test").APIResponse} response */
async function wholeAlertsAnswer(response) {
  const headers = response.headers();
  delete headers["content-encoding"];
  delete headers["content-length"];
  return { status: response.status(), headers, body: asWhole(await driverStep("wholeAlertsAnswer: response: text", response.text())) };
}

/** @param {string} body */
const asWhole = (body) => body.replace(/<template data-corten-read-again[^>]*><\/template>/g, "");

/** Seed the visit, not the page's own read or a fallback document load.
 * @param {import("@playwright/test").Page} page @param {string} url */
export async function wholeAlertsNavigation(page, url) {
  const { step } = steps(15_000, "whole alerts navigation did not settle in 15 s");
  const fixture = new URL(url);
  fixture.pathname = "/smoke/alerts/saving";
  /** @param {import("@playwright/test").Request} request */
  const visit = (request) => {
    const headers = request.headers();
    return request.url() === url && request.method() === "GET" && !request.isNavigationRequest() &&
      headers.corten === "nav" && headers.purpose !== "prefetch" && request.frame() === page.mainFrame();
  };
  let seed, serving, closing = false;
  const failures = [];
  const reread = Promise.withResolvers();
  /** @param {import("@playwright/test").Response} response */
  const answered = (response) => {
    const request = response.request();
    if (seed && request !== seed && response.ok() && visit(request)) reread.resolve(true);
  };
  /** @param {import("@playwright/test").Route} route */
  const serve = (route) => {
    const request = route.request();
    if (seed || closing || !visit(request)) return route.fallback();
    seed = request;
    serving = (async () => {
      const response = await route.fetch({ url: fixture.href, headers: { ...request.headers(), "accept-encoding": "identity" }, timeout: 6000 });
      await withCleanup(async () => {
        const answer = await wholeAlertsAnswer(response);
        if (closing) await route.abort();
        else await route.fulfill(answer);
      }, () => driverStep("wholeAlertsNavigation: serve: dispose", response.dispose()));
    })().catch(async (error) => {
      failures.push(error);
      await route.abort().catch(() => {});
    });
    return serving;
  };
  return withCleanup(async () => {
    page.on("response", answered);
    await step(() => page.route(url, serve));
    const initial = await step(() => page.evaluate(async (url) => {
      const before = history.length;
      (/** @type {any} */ (window)).__marker = 6;
      // Read the initial draw when this navigation finishes, before its timer can read again.
      const { committed, finished } = navigation.navigate(url);
      committed.catch(() => {});
      await finished;
      return { before, key: navigation.currentEntry?.key, status: document.getElementById("alert-status")?.textContent, at: location.href };
    }, url));
    if (!seed || initial.at !== url || initial.status !== "Saving...") throw new Error(`the seeded alerts visit did not draw Saving... at ${url}`);
    const read = await step(async () => {
      let timer;
      try {
        return await Promise.race([reread.promise, new Promise((resolve) => { timer = setTimeout(() => resolve(false), 6000); })]);
      } finally {
        clearTimeout(timer);
      }
    });
    const saved = read && await step(() =>
      page.waitForFunction(() => document.getElementById("alert-status")?.textContent === "Saved.", null, { timeout: 6000 }).catch(error => {
        if (error instanceof playwrightErrors.TimeoutError) return null;
        throw error;
      }),
    );
    if (saved) await step(() => saved.dispose());
    // A missing response or draw still needs a snapshot; a failed driver is not a failed assertion.
    const final = await step(() => page.evaluate(() => ({
      at: location.href, status: document.getElementById("alert-status")?.textContent,
      sameDocument: (/** @type {any} */ (window)).__marker === 6,
      entries: history.length, key: navigation.currentEntry?.key,
    })));
    return { initial, final, read, drawn: !!saved };
  }, async () => {
    closing = true;
    await cleanUp(
      () => page.off("response", answered),
      () => driverStep("whole alerts navigation: remove seed route", page.unroute(url, serve)),
      () => serving && within(6000, "drain the alerts navigation seed", serving),
      () => { if (failures.length) throw failures[0]; },
    );
  });
}

/** The receipt of a write, whose normal page waits for it to land. */
async function pendingAlert(page, origin) {
  const from = await page.evaluate(async () => {
    const res = await fetch("/alerts", { method: "POST", headers: { corten: "action", "content-type": "application/x-www-form-urlencoded" }, body: "id=ACME&above=175" });
    return /data-from="([^"]+)"/.exec(await res.text())?.[1];
  });
  if (!from) throw new Error("the alerts write returned no receipt");
  return new URL(from, origin).href;
}

/** Run in a disposable page: its clock and fetch observer live until that page closes.
 * @param {import("@playwright/test").Page} page @param {string} url */
export async function newsLeaveRead(page, url, leave = true) {
  const step = (name, run) => steps(5000, `News leave: ${name} did not settle in 5 s`).step(run);
  const now = Date.now();
  const frozen = now + 60_000;
  await step("install clock", () => page.clock.install({ time: now }));
  await step("pause clock", () => page.clock.pauseAt(frozen));
  const wait = await step("draw and qualify the alerts visit", () => page.evaluate(async ({ url, frozen, leave }) => {
    const visit = {}, signals = new WeakMap();
    let seed, newsSignal, seeded = false, pressed = false;
    const starts = [];
    navigation.addEventListener("navigate", (event) => {
      signals.set(event.signal, event.navigationType);
      if (event.info === visit) seed = event.signal;
      if (pressed && event.destination.url === new URL("/news", location.origin).href) newsSignal = event.signal;
    });
    const send = window.fetch;
    window.fetch = async (input, init) => {
      const at = new URL(input instanceof Request ? input.url : String(input), location.href);
      const signal = init?.signal;
      if (!signal || signal.aborted || !signals.has(signal) || at.origin !== location.origin ||
          (init?.method ?? (input instanceof Request ? input.method : "GET")).toUpperCase() !== "GET")
        return send(input, init);
      if (signal === newsSignal && at.pathname === "/news") {
        const response = await send(input, init);
        // Keep the old draw live through its timer. An already drawn News page would
        // disarm the timer even if the runtime forgot about the pending navigation.
        await new Promise((release) => { window.__smokeReleaseNews = release; });
        return response;
      }
      if (at.pathname !== "/alerts") return send(input, init);
      if (!seeded && signal === seed && at.href === url && new Headers(init?.headers).get("corten") === "nav") {
        seeded = true;
        // Only this visit gets the real still-saving fixture, without its part tags. Nothing is
        // tagged on the wire; an independent request even for the same URL is left alone.
        at.pathname = "/smoke/alerts/saving";
        const res = await send(at, init);
        if (!res.ok || res.redirected) throw new Error("the still-saving alerts fixture did not answer directly");
        const body = (await res.text()).replace(/<template data-corten-read-again[^>]*><\/template>/g, "")
          .replace('<p id="alert-status">', '<p id="alert-status" data-smoke-news-leave>');
        const headers = new Headers(res.headers);
        headers.delete("content-encoding");
        headers.delete("content-length");
        return new Response(body, { status: res.status, headers });
      }
      const start = { url: at.href, pressed, title: document.title, type: signals.get(signal), answered: false };
      starts.push(start);
      const res = await send(input, init);
      start.answered = res.ok;
      return res;
    };
    // This receipt is about starts, not responses, which may arrive after the press for a read
    // begun earlier. Neither route-delivery order nor the News title defines the cutoff.
    window.__smokeNewsLeave = starts;
    const { committed, finished } = navigation.navigate(url, { info: visit });
    committed.catch(() => {});
    await finished;
    const tag = document.head.querySelector("noscript[data-corten-read-again]");
    const delay = Number(tag?.getAttribute("data-corten-read-again")) * 1000;
    if (!seeded || location.href !== url || document.querySelector("#alert-status[data-smoke-news-leave]")?.textContent !== "Saving..." ||
        !Number.isFinite(delay) || !(delay > 0) || document.querySelector("main template[data-corten-read-again][data-from]") ||
        Date.now() !== frozen || starts.length)
      throw new Error("the seeded alerts draw was not armed on the paused clock");
    if (leave) {
      const news = document.querySelector('header a[href="/news"]');
      if (!(news instanceof HTMLAnchorElement)) throw new Error("the News link is missing");
      pressed = true;
      news.click();
    }
    return delay;
  }, { url, frozen, leave }));
  if (!leave) {
    await step("advance to just before the alerts timer", () => page.clock.runFor(wait - 1));
    if (await step("check before the alerts timer", () => page.evaluate(() => window.__smokeNewsLeave.length)))
      throw new Error("the alerts draw started a read before its timer was due");
    await step("advance through the alerts timer", () => page.clock.runFor(1));
    return steps(5000, "News leave: the armed draw's read was not answered in 5 s").poll(() => page.evaluate((url) => {
      const starts = window.__smokeNewsLeave;
      if (starts.length && (starts[0].url !== url || starts[0].pressed || starts[0].type !== "replace"))
        throw new Error("the timer read was not a replacement of this alerts draw");
      return starts[0]?.answered && starts[0];
    }, url));
  }
  const readAfterPress = () => {
    const read = window.__smokeNewsLeave.find((start) => start.pressed);
    if (read) throw new Error(`an alerts read started after pressing News (title: ${read.title})`);
    return location.pathname === "/news" && document.title === "News | Watchlist";
  };
  await steps(5000, "News leave: the pressed News response was not held in 5 s").poll(() =>
    page.evaluate(() => typeof window.__smokeReleaseNews === "function"));
  await step("advance through the alerts timer with News pending", () => page.clock.runFor(wait));
  await step("check the pending navigation", () => page.evaluate(readAfterPress));
  await step("release News after the alerts timer", () => page.evaluate(() => {
    if (document.querySelector("#alert-status[data-smoke-news-leave]")?.textContent !== "Saving...")
      throw new Error("the seeded alerts draw did not survive until the timer was due");
    window.__smokeReleaseNews();
  }));
  await steps(5000, "News leave: News was not drawn in the same document within 5 s").poll(() => page.evaluate(readAfterPress));
  await step("advance past the next alerts timer", () => page.clock.runFor(2 * wait));
  if (!await step("check for reads after pressing News", () => page.evaluate(readAfterPress))) throw new Error("News did not stay drawn");
}

/** Both arms start from a fresh document; the timer must actually read when we do not leave. */
async function newsLeaveCheck(browser) {
  for (const leave of [false, true]) {
    await withPage(browser, leave ? "leave alerts for News" : "stay on the armed alerts draw", async (page) => {
      const { step } = steps(10_000, "News leave: setup did not settle in 10 s");
      await step(() => page.goto(new URL("/alerts", base).href));
      const url = await step(() => pendingAlert(page, base));
      await newsLeaveRead(page, url, leave);
    }, 5000);
  }
}

export async function pageRefresh(page, swaps, noSwaps, errors, signsIn) {
  // A page that waits for a write (ReadAgain) reads itself again until the write is in,
  // however it was reached: a full load, or the runtime's navigation (a link, or a data-patch
  // form's corten-location, which navigates the same way). Each read is the same URL in place of
  // the history entry, and a navigation away stops it.
  // A write that has not landed: an alert saved as the form saves one, whose answer names the
  // page that waits for it (`/alerts?saved=..`); the store's reads see it 1.5 s later.
  const pending = () => pendingAlert(page, base);
  /** Navigates the runtime's way, and waits until the page is there, still saving. @param {string} url */
  const go = async (url) => {
    await page.evaluate((url) => (/** @type {any} */ (window)).navigation.navigate(url), url);
    await page.waitForFunction((url) => location.href === url && document.getElementById("alert-status")?.textContent === "Saving...", url);
  };
  const saved = () => page.textContent("#alert-status");
  const savedSoon = () =>
    page.waitForFunction(() => document.getElementById("alert-status")?.textContent === "Saved.", null, { timeout: 6000 });

  {
    // The alerts page asks for its status line and list to be read again (ReadAgain::from in the
    // page): with JavaScript only they are read, from their route as a patch, however the page was
    // reached, and the form beside them stays as the user has it. Its head's ReadAgain is for a
    // browser without JavaScript.
    {
      const { step } = steps(15_000, "the first alerts part did not draw and settle in 15 s");
      const url = await step(pending);
      // Use the real renderer, not the race between the browser's first poll and the store's
      // 1.5 s lag. Only the document and its first part read render as still saving. Hold the
      // first read until the original DOM is captured, the next until the asking patch is seen.
      const fixture = alertsReadFixture(url);
      const { parts, whole, onPart } = fixture;
      page.on("request", onPart);
      let before, regionStayed;
      let failed = false;
      try {
        await step(() => page.route(url, fixture.saving));
        await step(() => fixture.goto(page));
        const region = await step(() => liveRegion(page, "alert-status"));
        regionStayed = region.stayed;
        before = await step(() => page.evaluateHandle(captureAlertsDraw));
        await step(() => page.fill("input[name=above]", "123.45"));
        const entries = await step(() => page.evaluate(() => {
          (/** @type {any} */ (window)).__marker = 8;
          return history.length;
        }));
        fixture.first.resolve();
        const tagged = await step(async () => {
          const draw = await page.waitForFunction((read) => read(), before, { timeout: 6000 });
          try {
            return await draw.jsonValue();
          } finally {
            await draw.dispose();
          }
        });
        check(
          "a page part's answer that asks again takes the place of the tag that asked",
          parts[0] === url && askingInPlace(tagged, url),
          `${JSON.stringify(tagged)} after ${parts[0]}`,
        );
        fixture.next.resolve();
        await step(savedSoon);
        const regionKept = await step(() => {
          regionStayed = undefined;
          return region.stayed();
        });
        check("reading an alert's status again replaces only the live region's message", regionKept);
        const terminal = await step(saved);
        check(
          "a page's part waiting for a write is read again after a full load, not the page",
          region.text === "Saving..." && terminal === "Saved." && fixture.stopped() && page.url() === url,
          `${region.text} -> ${terminal} after ${parts.length} part and ${whole.size} page reads`,
        );
        const kept = await step(() => page.evaluate(() => ({
          marker: (/** @type {any} */ (window)).__marker,
          entries: history.length,
          above: /** @type {HTMLInputElement | null} */ (document.querySelector("input[name=above]"))?.value,
        })));
        check("reading a page's part keeps the document, its history entry and the form", kept.marker === 8 && kept.entries === entries && kept.above === "123.45", JSON.stringify(kept));
      } catch (error) {
        failed = true;
        page.off("request", onPart);
        throw error;
      } finally {
        await cleanUp(
          () => fixture.close(page),
          () => regionStayed && within(3000, "release the alerts live-region check", regionStayed()),
          () => before && within(3000, "release the original alerts DOM handle", before.dispose()),
        ).catch((error) => {
          if (!failed) {
            page.off("request", onPart);
            throw error;
          }
          console.error("Alerts cleanup also failed:", error);
        });
      }
      await page.waitForTimeout(2200);
      check("a page's part stops once its patch no longer asks", fixture.stopped(), `expected two reads of ${url}; got ${JSON.stringify(parts)} and ${whole.size} page reads`);
      if (swaps) {
        const from = parts.length;
        await go(await pending());
        await savedSoon();
        check(
          "a page's part reached by the runtime's navigation is read again, not the page",
          (await saved()) === "Saved." && parts.length > from && whole.size === 1,
          `${await saved()} after ${parts.length - from} part reads, ${whole.size} page loads (the navigation's)`,
        );
        // Away before the read: the runtime's navigation leaves the page, and its part is not read.
        await go(await pending());
        const left = parts.length;
        await page.click('header a[href="/news"]');
        await page.waitForFunction(() => document.title === "News | Watchlist");
        await page.waitForTimeout(2200);
        check("navigating away stops a page's part reads", parts.length === left, `${parts.length - left} more reads`);
      } else {
        for (const name of ["a page's part reached by the runtime's navigation is read again, not the page", "navigating away stops a page's part reads"]) skip(name, noSwaps);
      }
      page.off("request", onPart);
    }
  }

  // These read the page whole: its head asks to read again, without the part's tag.
  // Fetched uncompressed: Playwright does not decode zstd, which Firefox asks for.
  const wholeOnly = async (/** @type {import("@playwright/test").Route} */ route) => {
    if (route.request().headers()["corten"] === "action") return route.fallback();
    const res = await route.fetch({ headers: { ...route.request().headers(), "accept-encoding": "identity" } });
    await route.fulfill(await wholeAlertsAnswer(res));
  };
  /** @type {string[]} */
  const reads = [];
  const onSaved = (/** @type {import("@playwright/test").Request} */ r) => r.url().includes("/alerts") && reads.push(r.url());
  await withCleanup(async () => {
    page.on("request", onSaved);
    await driverStep("whole alerts read: install route **/alerts?saved=*", page.route("**/alerts?saved=*", wholeOnly));
    await page.goto(await pending());
    const waiting = await saved();
    await page.evaluate(() => ((/** @type {any} */ (window)).__marker = 5));
    await savedSoon();
    check("a page waiting for a write reads itself again after a full load", waiting === "Saving..." && (await saved()) === "Saved.", `${waiting} -> ${await saved()}`);
    if (swaps) check("reading again keeps the document", await page.evaluate(() => (/** @type {any} */ (window)).__marker === 5));
    else skip("reading again keeps the document", noSwaps);
    const settled = reads.length;
    await page.waitForTimeout(2200);
    check("it stops once the page no longer asks", reads.length === settled, `${reads.length - settled} more reads`);
    // At a place on the page (a write redirected to `route.at(..)`): read again all the same.
    await page.goto(`${await pending()}#alert-status`);
    await savedSoon();
    check("a page at a place (#id) reads itself again too", (await saved()) === "Saved." && new URL(page.url()).hash === "#alert-status", `${await saved()} ${page.url()}`);
    // A query a script put in the address (corten-ui's rows::sort writes the order it shows) is
    // read again with the page, so the page read again draws what is on screen.
    {
      await page.goto(await pending());
      const from = reads.length;
      await page.evaluate(() => {
        const to = new URL(location.href);
        to.searchParams.set("shown", "1");
        history.replaceState(history.state, "", to);
      });
      await savedSoon();
      const again = reads.slice(from);
      check(
        "a page reads itself again at the address a script replaced",
        (await saved()) === "Saved." && again.length > 0 && again.every((u) => new URL(u).searchParams.get("shown") === "1"),
        `${await saved()} ${again.join()}`,
      );
    }
    // A script's replaceState while a read is on its way (a sort clicked as it polls) cancels that
    // read; the next is still made, at the address the script put, so the page does not stop short
    // of the write.
    if (swaps) {
      // The page's load is given a document still saving for a write's receipt whatever the store
      // says by then (#2014): the page the server draws for that receipt, with its status line and
      // its head's read-again tag as the server draws them while the write has not landed. The
      // store's reads see a write 1.5 s after it, and the round trip between the write and the read
      // of its page can take longer on a loaded machine, so the case does not depend on it. The
      // runtime's reads of a page (a `corten: nav` or `page` request that is not a prefetch) are
      // recorded from the start of that document whatever their address, which is loaded after a
      // blank one so no read of an earlier document counts, and its first read of the alerts page is
      // held from before the load, so the read held is the first however soon it comes; it must be
      // the document's first read, of the receipt's address. The case requires that read still on its
      // way when the script replaces the address (the navigation reading it not yet ended), that
      // navigation cancelled by the replaceState, and the read failing after it while it is still
      // held (not once it is let go); then every later read made at its address with only `shown`
      // changed, one of them answered with success, `Saved.` drawn in the same document, and the
      // page left at that address. Each wait has its own bound, and a result after it fails the case;
      // once a step fails, the case does no more page work. The hold is let go and the route and
      // listeners removed however the case ends.
      const name = "a read a script's replaceState cancels on its way is made again";
      /** A write, and the page the server draws for its receipt's address. */
      const capture = () =>
        page.evaluate(async () => {
          const res = await fetch("/alerts", { method: "POST", headers: { corten: "action", "content-type": "application/x-www-form-urlencoded" }, body: "id=ACME&above=175" });
          const from = /data-from="([^"]+)"/.exec(await res.text())?.[1];
          if (!from) return null;
          // Drawn as the page a write's redirect brings (`corten: page`), a full load's.
          const doc = await fetch(from, { headers: { corten: "page" }, cache: "no-store" });
          return { from, status: doc.status, headers: [...doc.headers], body: await doc.text() };
        });
      const statusLine = /<p id="alert-status">(?:Saving\.\.\.|Saved\.)<\/p>/;
      /** The head's read-again tag the server draws (`ReadAgain`, one of the page's own head tags) while a write has not landed. */
      const readAgainTag = '<noscript data-corten-read-again="1" data-corten-head><meta http-equiv="refresh" content="1"></noscript>';
      /**
       * The receipt's page as the server draws it while the write has not landed, read whole, or
       * null for a page that is not the receipt's: the same document whether the store had the
       * write by the time of the read or not, as its status line and its head's read-again tag are
       * put in place of whatever the server drew for them.
       * @param {string} body
       */
      const asSaving = (body) => {
        if (!statusLine.test(body) || !body.includes("</title>")) return null;
        const untagged = body.replace(/<noscript data-corten-read-again[^>]*>[\s\S]*?<\/noscript>/g, "");
        return asWhole(untagged.replace(statusLine, '<p id="alert-status">Saving...</p>').replace("</title>", `</title>${readAgainTag}`));
      };
      /** The address without its fragment, which a request does not carry. @param {string} url */
      const bare = (url) => {
        const at = new URL(url);
        at.hash = "";
        return at.href;
      };
      /** The alerts page and its reads. @param {URL} url */
      const alerts = (url) => url.pathname === "/alerts";
      /**
       * Whether `request` is the runtime's read of a page (not a load, and not a prefetch), whatever
       * its address. @param {import("@playwright/test").Request} request
       */
      const isRead = (request) =>
        !request.isNavigationRequest() && request.method() === "GET" && ["nav", "page"].includes(request.headers()["corten"] ?? "") && request.headers()["purpose"] !== "prefetch";
      /** The document the page's load is given. @type {{ status: number, headers: Record<string, string>, body: string } | null} */
      let served = null;
      /** The receipt's address, and the one every read after the held one must be of. */
      let address = "";
      let expected = "";
      /** The page's reads of itself, from the start of the replayed document. @type {import("@playwright/test").Request[]} */
      const polls = [];
      let recording = false;
      /** The read held, once there is one, and whether it failed while the hold was still on. @type {import("@playwright/test").Request | null} */
      let heldRead = null;
      let shut = true;
      /** Set as the script's replaceState is about to run. */
      let mutating = false;
      /** When the held read failed while still held: before the replaceState or after it. @type {"" | "before" | "after"} */
      let failedShut = "";
      let release = () => {};
      const released = new Promise((resolve) => (release = () => resolve(undefined)));
      let holding = () => {};
      const isHeld = new Promise((resolve) => (holding = () => resolve(true)));
      let loaded = false;
      const slow = async (/** @type {import("@playwright/test").Route} */ route) => {
        const request = route.request();
        if (!loaded && served && request.isNavigationRequest() && bare(request.url()) === address) {
          loaded = true;
          return route.fulfill(served);
        }
        if (heldRead || !isRead(request)) return route.fallback();
        heldRead = request;
        holding();
        await released;
        await route.fallback().catch(() => {});
      };
      /** The status of each finished read of the address the next must read. @type {Promise<number>[]} */
      const answered = [];
      const onRequest = (/** @type {import("@playwright/test").Request} */ r) => void (recording && isRead(r) && polls.push(r));
      const onFailed = (/** @type {import("@playwright/test").Request} */ r) => void (r === heldRead && shut && !failedShut && (failedShut = mutating ? "after" : "before"));
      const onFinished = (/** @type {import("@playwright/test").Request} */ r) =>
        void (expected && isRead(r) && bare(r.url()) === expected && answered.push(driverStep("pageRefresh: onFinished: response", r.response()).then((res) => res?.status() ?? 0, () => 0)));
      /** Where the case stopped, if it did. */
      let stopped = "";
      let waiting = "";
      /** The case's outcome, read before its teardown. */
      let outcome = { status: "", at: "", later: /** @type {string[]} */ ([]), statuses: /** @type {number[]} */ ([]) };
      page.on("request", onRequest);
      page.on("requestfailed", onFailed);
      page.on("requestfinished", onFinished);
      try {
        // Armed inside the guard: the read the route holds is let go however the steps end.
        await reportChecksAfter((record) => withCleanup(async () => {
          const got = await capture();
          const body = got?.status === 200 ? asSaving(got.body) : null;
          if (!got || !body) stopped = `the fixture drew no page for its write: ${got ? `${got.status}` : "no receipt"}`;
          else {
            address = bare(new URL(got.from, base).href);
            const next = new URL(address);
            next.searchParams.set("shown", "2");
            expected = next.href;
            served = { status: got.status, headers: Object.fromEntries(got.headers.filter(([header]) => !/^content-(encoding|length)$/i.test(header))), body };
            await page.goto("about:blank");
            recording = true;
            await driverStep("slow alerts read: install route", page.route(alerts, slow));
            await page.goto(address);
            await page.evaluate(() => ((/** @type {any} */ (window)).__replayed = 7));
            waiting = (await saved()) ?? "";
            const held = await steps(5000, "no read held within 5 s").step(() => isHeld).catch(() => false);
            // The page's event for the read held may come a moment after its route.
            if (held) await pollFor(1000, async () => polls.length > 0);
            if (!held) stopped = "no read held within 5 s";
            else if (polls[0] !== heldRead || bare(/** @type {import("@playwright/test").Request} */ (heldRead).url()) !== address)
              stopped = `the document's first read was ${polls[0]?.url() ?? "none"}, not ${address}`;
            else if (failedShut) stopped = "the held read failed before the script replaced the address";
            else {
              // In one task: whether the runtime's navigation reading the page is still on its way (a
              // navigation that ended is no longer `navigation.transition`), then the replaceState,
              // and how that navigation ends. Its read is the one held: the document's first read, and
              // still held.
              mutating = true;
              const cancelled = await within(
                5000,
                "the navigation reading the page did not end within 5 s of the replaceState",
                page.evaluate(
                  () =>
                    new Promise((resolve) => {
                      const on = /** @type {any} */ (window).navigation?.transition;
                      if (!on) return resolve("no navigation reading the page was on its way at the replaceState");
                      on.finished.then(
                        () => resolve("the navigation reading the page finished after the replaceState"),
                        (/** @type {unknown} */ e) => resolve(e instanceof DOMException && e.name === "AbortError" ? "" : `the navigation reading the page failed with ${String(e)}`),
                      );
                      const to = new URL(location.href);
                      to.searchParams.set("shown", "2");
                      history.replaceState(history.state, "", to);
                    }),
                ),
              ).catch((/** @type {unknown} */ e) => (e instanceof Error ? e.message.split("\n")[0] : String(e)));
              if (cancelled) stopped = cancelled;
              // Its failure's event may come a moment after the navigation ends; "" is no answer yet.
              else if (!(await pollFor(5000, async () => failedShut || undefined))) stopped = "the held read did not fail while held within 5 s";
              else if (failedShut !== "after") stopped = "the held read failed before the script replaced the address";
            }
          }
        }, async () => {
          shut = false;
          release();
          try {
            await driverStep("slow alerts read: remove route", page.unroute(alerts, slow));
          } catch (error) {
            if (stopped) record(name, false, stopped);
            throw error;
          }
        }));
        if (!stopped) {
          const drawn = await pollFor(6000, () =>
            page.evaluate(() => document.getElementById("alert-status")?.textContent === "Saved." && (/** @type {any} */ (window)).__replayed === 7),
          );
          if (!drawn) stopped = "Saved. not drawn in the same document within 6 s";
          // The answered read's event may come a moment after its page is drawn.
          else if (!(await pollFor(1000, async () => answered.length > 0))) stopped = "no read of the replaced address finished within 1 s";
          else
            outcome = {
              status: (await saved()) ?? "",
              at: page.url(),
              later: polls.slice(1).map((r) => r.url()),
              statuses: await steps(1000, "the reads' answers not read within 1 s").step(() => Promise.all(answered)).catch(() => []),
            };
        }
      } finally {
        page.off("request", onRequest);
        page.off("requestfailed", onFailed);
        page.off("requestfinished", onFinished);
      }
      check(
        name,
        !stopped &&
          waiting === "Saving..." &&
          outcome.status === "Saved." &&
          outcome.later.length > 0 &&
          outcome.later.every((url) => bare(url) === expected) &&
          outcome.statuses.some((code) => code >= 200 && code < 300) &&
          outcome.at === expected,
        `${stopped ? `${stopped}; ` : ""}${waiting || "(not loaded)"} -> ${outcome.status || "(not read)"} at ${outcome.at || "(not read)"}; reads after the held one ${outcome.later.join() || "none"}, wanted ${expected || "(none)"}; answered ${outcome.statuses.join() || "none"}`,
      );
    } else {
      skip("a read a script's replaceState cancels on its way is made again", noSwaps);
    }
    if (swaps) {
      const url = await pending();
      const { initial, final, read, drawn } = await wholeAlertsNavigation(page, url);
      const missing = read ? "a successful alerts reread did not draw Saved. within 6 s" : "no successful alerts read after the seeded navigation";
      check(
        "a page reached by the runtime's navigation reads itself again in place",
        drawn && final.status === "Saved." && final.at === url && final.sameDocument,
        drawn ? `${initial.status} -> ${final.status} at ${final.at}; same document: ${final.sameDocument}` : missing,
      );
      check(
        "each read replaces the history entry",
        drawn && !!initial.key && final.key === initial.key && final.entries === initial.before + 1,
        drawn ? `${initial.before} -> ${final.entries}; kept entry: ${final.key === initial.key}` : missing,
      );
      await newsLeaveCheck(page.context().browser());
      check("navigating away stops the reads", true);
    } else {
      for (const name of ["a page reached by the runtime's navigation reads itself again in place", "each read replaces the history entry", "navigating away stops the reads"]) skip(name, noSwaps);
    }
  }, () => cleanUp(
    () => page.off("request", onSaved),
    () => driverStep("whole alerts read: remove route **/alerts?saved=*", page.unroute("**/alerts?saved=*", wholeOnly)),
  ));

  // A data-patch write answered in place while its read catches up (ReadAgain::from): the
  // status line is patched, then read again from its route (`corten: action`) until the write
  // is in, with no navigation; the button keeps focus, and a navigation away stops the reads.
  /** @type {string[]} */
  const again = [];
  const onAgain = (/** @type {import("@playwright/test").Request} */ r) =>
    r.method() === "GET" && r.url().includes("/alerts?saved=") && r.headers()["corten"] === "action" && again.push(r.url());
  await withCleanup(async () => {
    page.on("request", onAgain);
    const save = 'form[action="/alerts"] button';
    const submit = async () => {
      await page.fill("input[name=above]", "150");
      await page.focus(save);
      await driverStep("pageRefresh: submit: press", page.keyboard.press("Enter"), 30_000);
      await page.waitForFunction(() => document.getElementById("alert-status")?.textContent === "Saving...");
    };
    await page.goto(`${base}/alerts`);
    // A price the server refuses: the form comes back with the field marked and its message,
    // and focus on it.
    const errorsAtRefusal = errors.length;
    await page.fill("input[name=above]", "1.234");
    const belowFold = await driverStep("pageRefresh: belowFold: evaluate", page.locator(save).evaluate((button) => {
      const submit = /** @type {HTMLButtonElement} */ (button);
      const field = document.querySelector("input[name=above]");
      const spacer = document.createElement("div");
      spacer.id = "smoke-refusal-spacer";
      spacer.append(...Array.from({ length: 200 }, () => document.createElement("br")));
      document.querySelector("main")?.prepend(spacer);
      submit.focus({ preventScroll: true });
      scrollTo({ top: 0, behavior: "instant" });
      const below = !!field && field.getBoundingClientRect().top >= innerHeight;
      submit.click();
      return below;
    }), 30_000);
    const refused = await withCleanup(
      async () => {
        const handle = await driverStep("refused patch field: observe the marked field, message, focus and scroll", page.waitForFunction(() => {
          const field = /** @type {HTMLInputElement | null} */ (document.querySelector('input[name=above][aria-invalid="true"]'));
          if (!field || document.activeElement !== field || field.value !== "1.234") return false;
          const rect = field.getBoundingClientRect();
          return rect.bottom > 0 && rect.top < innerHeight && scrollY > 0
            && document.getElementById("alert-form-above-error")?.textContent === "Enter a price in dollars and cents, such as 129.99.";
        }, undefined, { timeout: 5000 }).catch((error) => {
          if (error instanceof playwrightErrors.TimeoutError) return null;
          throw error;
        }), 10_000);
        if (!handle) return false;
        await driverStep("refused patch field: release observation", handle.dispose());
        return true;
      },
      () => driverStep("refused patch field: remove spacer", page.evaluate(() => document.getElementById("smoke-refusal-spacer")?.remove())),
    );
    check(
      "a refused patch field below the fold comes back marked, with its message and focus in view",
      belowFold && refused,
      `below fold before submit: ${belowFold}; marked, message, focus and in view within 5 s: ${refused}`,
    );
    // The browser logs the 422 as a failed resource; Corten adds nothing.
    const refusedLogs = errors.slice(errorsAtRefusal);
    check("a refused field logs no console error of Corten's", refusedLogs.every((e) => e.includes("422")), refusedLogs.join(" | "));
    errors.splice(errorsAtRefusal);
    // The same refusal from a form with controls named after the members the runtime reads on it
    // (whether it is on the page and holds focus): focus goes from its button to the marked field.
    // Sent by keys: Playwright's own fill and click read the form's getAttribute.
    const errorsAtShadowed = errors.length;
    await page.evaluate((names) => {
      const form = /** @type {Element} */ (document.getElementById("alert-form"));
      form.insertAdjacentHTML("afterbegin", __html(names.map((name) => `<input type="hidden" name="${name}" value="x" disabled>`).join("")));
      /** @type {HTMLInputElement} */ (Element.prototype.querySelector.call(form, "input[name=above]")).value = "1.235";
      /** @type {HTMLElement} */ (Element.prototype.querySelector.call(form, "button")).focus();
    }, shadowing);
    await driverStep("pageRefresh: page: press", page.keyboard.press("Enter"), 30_000);
    const shadowRefused = await page
      .waitForFunction(
        () => {
          const field = document.querySelector('#alert-form input[name=above][aria-invalid="true"]');
          return !!field && document.activeElement === field && !document.querySelector("#alert-form input[name=hasAttribute]");
        },
        null,
        { timeout: 5000 },
      )
      .then(() => true, () => false);
    const shadowLogs = errors.slice(errorsAtShadowed);
    check(
      "a refused field in a form with controls named after the members the runtime reads on it gets focus",
      shadowRefused && shadowLogs.every((e) => e.includes("422")),
      shadowLogs.join(" | "),
    );
    errors.splice(errorsAtShadowed);
    await page.evaluate(() => ((/** @type {any} */ (window)).__marker = 7));
    await submit();
    await savedSoon();
    check(
      "a patch waiting for a write is read again from its route until the write is in",
      (await saved()) === "Saved." && again.length > 0 && page.url() === `${base}/alerts` && (await page.evaluate(() => (/** @type {any} */ (window)).__marker === 7)),
      `${await saved()} after ${again.length} reads at ${page.url()}`,
    );
    check("reading a patch again keeps focus", await page.evaluate(() => document.activeElement?.textContent === "Save alert"));
    // The list read again with the status line shows the alert once it is in; a remove is a write
    // of its own, read again until the list no longer has it. The list is the browser's, kept under
    // its visitor cookie, which this browser does not send over http.
    const listed = () => page.$$eval("#alert-list li span", (spans) => spans.map((s) => s.textContent));
    if (signsIn) {
      // The writes above saved ACME at $175.00; this one, at $150.00, is the only such alert.
      const shown = await listed();
      check("a saved alert is listed once it lands", shown.filter((s) => s === "ACME above $150.00").length === 1, shown.join(", "));
      await page.click("#alert-list li:last-child button");
      await page.waitForFunction(() => document.getElementById("alert-status")?.textContent === "Saving...", null, { timeout: 5000 });
      await savedSoon();
      const left = await listed();
      check("a removed alert leaves the list once the removal lands", left.length === shown.length - 1 && (await saved()) === "Saved.", `${shown.length} -> ${left.length}`);
    } else {
      for (const name of ["a saved alert is listed once it lands", "a removed alert leaves the list once the removal lands"]) skip(name, "the browser does not send Secure cookies over http");
    }
    // The save after the refusal above answered the whole form, so the field is no longer marked.
    const cleared = await page.evaluate(() => !document.querySelector("#alert-form [aria-invalid]") && !document.getElementById("alert-form-above-error"));
    check("a save after a refusal clears the field's error", cleared);
    const done = again.length;
    await page.waitForTimeout(2200);
    check("it stops once the patch no longer asks", again.length === done, `${again.length - done} more reads`);
    await submit();
    await page.click('header a[href="/news"]');
    await page.waitForFunction(() => document.title === "News | Watchlist");
    const away = again.length;
    await page.waitForTimeout(2200);
    check("navigating away stops a patch's reads", again.length === away, `${again.length - away} more reads`);
    await failedAlertsRead(page, errors, again, submit, saved);
  }, async () => { page.off("request", onAgain); });

  // data-reload: the link loads the whole document instead of swapping <main>.
  await page.evaluate(() => {
    (/** @type {any} */ (window)).__marker = 4;
    document.querySelector("main")?.insertAdjacentHTML("beforeend", __html('<a id="reload-link" href="/" data-reload>Home</a>'));
  });
  await page.click("#reload-link");
  await page.waitForFunction(() => document.title === "Stocks | Watchlist");
  check("data-reload loads the whole document", await page.evaluate(() => (/** @type {any} */ (window)).__marker === undefined));
}

/** A failed server read stops the reads and leaves the last part in place.
 * @param {import("@playwright/test").Page} page @param {string[]} errors @param {string[]} again
 * @param {() => Promise<void>} submit @param {() => Promise<string | null>} saved */
export async function failedAlertsRead(page, errors, again, submit, saved) {
  const errorsBefore = errors.length;
  const name = "failed alerts read";
  const fixture = watchRoute(page, name, "**/alerts?saved=*", (route) =>
    route.request().headers()["corten"] === "action"
      ? deliverFixture(`${name}: fulfill the 502`, route, { status: 502, contentType: "text/html", body: "<p>Bad gateway</p>" })
      : driverStep(`${name}: fall back for other requests`, route.fallback()));
  let logged = [];
  const observed = await withCleanup(async () => {
    await fixture.install();
    await page.goto(`${base}/alerts`);
    const readsBefore = again.length;
    await submit();
    for (let i = 0; i < 40 && again.length === readsBefore; i++) await page.waitForTimeout(100);
    const failedAt = again.length;
    await page.waitForTimeout(2200);
    const first = failedAt - readsBefore;
    const later = again.length - failedAt;
    return { first, later, text: first === 1 && later === 0 ? await saved() : null };
  }, async () => {
    try {
      await fixture.remove();
    } finally {
      // Include errors delivered during removal, except the browser's own failed resource.
      logged = errors.splice(errorsBefore).filter((e) => !e.includes("502"));
    }
  });
  check(
    "a read the server fails stops the reads, without a console error",
    observed.first === 1 && observed.later === 0 && observed.text === "Saving..." && logged.length === 0,
    `${observed.first} then ${observed.later} reads, ${logged.join(" | ")}`,
  );
}
