import { driverStep, withPage, base, check } from "./helpers.mjs";

/** A served module's text with its imports of the runtime pointed at another URL of it, `?second`. @param {string} text */
const throughSecond = (text) => text.replace(/(\/corten\/[^/"'`]+\/corten\.js)(["'`])/g, "$1?second$2");

/**
 * Serves `file` (a component script's name under scripts/) to `page` importing the runtime through
 * `?second`, and counts what shows the rewrite took: the answers whose body it changed, and the
 * second runtime's warning.
 * @param {import("@playwright/test").Page} page @param {string} file
 */
async function routeThroughSecond(page, file) {
  const seen = { routed: 0, changed: 0, warned: 0 };
  page.on("console", (m) => m.type() === "warning" && m.text().startsWith("corten: another runtime") && seen.warned++);
  await page.route(
    (url) => url.pathname.endsWith(`/scripts/${file}`),
    async (route) => {
      const response = await route.fetch({ headers: { ...route.request().headers(), "accept-encoding": "identity" } });
      const text = await driverStep("routeThroughSecond: text: text", response.text());
      const body = throughSecond(text);
      seen.routed += 1;
      if (body !== text) seen.changed += 1;
      // Its own length and coding no longer describe the body.
      const headers = { ...response.headers() };
      delete headers["content-length"];
      delete headers["content-encoding"];
      await route.fulfill({ response, headers, body });
    },
  );
  return seen;
}
/**
 * A second copy of the runtime on a page (a script imported after a deploy that changed the
 * runtime names the new one's URL) adds no listener, policy or element, and hands its exports'
 * calls to the first. One from before the slot leaves none to hand to: the second then does
 * nothing and its calls ask for a reload.
 * @param {import("@playwright/test").Browser} browser
 * @param {string} live the live prices component's selector
 */
export async function secondRuntime(browser, live) {
  // Loaded after the page: a link and a data-patch submit are each sent once, by the first.
  {
    /** @type {string[]} */
    const errors = [];
    /** @type {string[]} */
    const warned = [];
    let reads = 0;
    let submits = 0;
    let second = { error: "not run", slot: "", exported: "" };
    let arrived = "";
    await withPage(browser, "duplicate runtime", async (twice) => {
      // The runtime's own errors (a second policy of its name, a second element definition), not the network's.
      twice.on("console", (m) => {
        if (m.type() === "error" && /corten|polic/i.test(m.text())) errors.push(m.text().slice(0, 200));
        if (m.type() === "warning" && m.text().startsWith("corten: another runtime")) warned.push(m.text());
      });
      twice.on("pageerror", (error) => errors.push(String(error).slice(0, 200)));
      await twice.goto(base);
      second = await twice.evaluate(async () => {
        const runtime = /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src$="/corten.js"]')).src;
        try {
          await (await import(runtime)).ready;
          // Another URL is another module: it runs again, as a deploy's new runtime would.
          await (await import(`${runtime}?second`)).ready;
          const slot = /** @type {any} */ (globalThis)[Symbol.for("corten.runtime")];
          // Every export of the module is in the slot, so one added later cannot skip the hand-over.
          const exported = Object.keys(await import(runtime)).sort().join(",");
          return { error: "", slot: Object.isFrozen(slot?.exports) ? Object.keys(slot.exports).sort().join(",") : "", exported };
        } catch (error) {
          return { error: String(error), slot: "", exported: "" };
        }
      });
      twice.on("request", (r) => {
        const path = new URL(r.url()).pathname;
        if (path === "/alerts" && r.headers()["corten"] === "nav") reads++;
        if (path === "/" && r.headers()["corten"] === "action") submits++;
      });
      // A data-patch read of a part, which each runtime with a submit listener would send.
      await twice.evaluate(() => {
        const form = document.createElement("form");
        form.id = "read-twice";
        form.method = "get";
        form.action = "/";
        form.setAttribute("data-patch", "");
        const button = document.createElement("button");
        button.textContent = "Read";
        form.append(button);
        /** @type {HTMLElement} */ (document.querySelector("main")).prepend(form);
      });
      const answered = twice.waitForResponse((r) => new URL(r.url()).pathname === "/" && r.request().headers()["corten"] === "action", { timeout: 5000 }).catch(() => null);
      await twice.click("#read-twice button");
      if (!await answered) throw new Error("second runtime: no action response within 5 s");
      await twice.waitForTimeout(500);
      await twice.evaluate(() => {
        const link = document.createElement("a");
        link.id = "to-alerts-twice";
        link.href = "/alerts";
        link.textContent = "Alerts";
        /** @type {HTMLElement} */ (document.querySelector("main")).prepend(link);
      });
      await twice.click("#to-alerts-twice");
      await twice.waitForURL(`${base}/alerts`, { timeout: 5000 });
      // Time for a second runtime's fetch of the same link to be sent, were there one.
      await twice.waitForTimeout(500);
      arrived = new URL(twice.url()).pathname;
    });
    check(
      "a second runtime on the page adds no listener: it loads with one warning, a data-patch submit and a link are each sent once",
      second.error === "" && second.slot !== "" && second.slot === second.exported && submits === 1 && reads === 1 && arrived === "/alerts" && errors.length === 0 && warned.length === 1,
      `${JSON.stringify(second)}, submits: ${submits}, reads of /alerts: ${reads}, at: ${arrived}, warnings: ${warned.length}, errors: ${errors.join(" | ")}`,
    );
  }

  // A component script that imports the second runtime: its handler's keep() and subscribe() reach
  // the first, which runs the handler, so its feed goes live.
  {
    let seen = { routed: 0, changed: 0, warned: 0 };
    let status = null;
    await withPage(browser, "second runtime feed", async (handed) => {
      seen = await routeThroughSecond(handed, "live_prices.js");
      await handed.goto(base);
      await handed.waitForSelector(`${live}[data-status="live"]`, { timeout: 15_000 });
      status = await handed.getAttribute(live, "data-status");
    });
    check(
      "a handler whose script imports a second runtime keeps its state and subscribes through the first",
      seen.changed > 0 && seen.changed === seen.routed && seen.warned === 1 && status === "live",
      `${JSON.stringify(seen)}, status: ${status}`,
    );
  }

  // patchRoots() through the second runtime opts the first in, and its lookup sees the first's patch.
  {
    let roots = { replaced: "not run", routed: 0, changed: 0, warned: 0 };
    await withPage(browser, "second runtime patch", async (scoped) => {
      const seen = await routeThroughSecond(scoped, "scoped_page.js");
      await scoped.goto(`${base}/smoke/scoped`);
      await scoped.waitForFunction(() => document.querySelector("output")?.value === "CSS1Compat", undefined, { timeout: 15_000 });
      const replaced = await scoped.evaluate(async () => {
        const { patch } = await import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src$="/corten.js"]')).src);
        const __html = /** @type {any} */ (window).__html;
        const out = /** @type {HTMLOutputElement} */ (document.querySelector("output"));
        const wrapper = document.createElement("section");
        wrapper.id = "second-patch-root";
        out.before(wrapper);
        wrapper.append(out);
        await patch(__html('<section id="second-patch-root"></section>'));
        return out.dataset.patchRoot ?? "unset";
      });
      roots = { replaced, ...seen };
    });
    check(
      "patchRoots() through a second runtime sees the first runtime's patch",
      roots.changed > 0 && roots.changed === roots.routed && roots.warned === 1 && roots.replaced === "second-patch-root",
      JSON.stringify(roots),
    );
  }

  // A first runtime from before the slot (none set, its <corten-live> defined): the second does
  // nothing, a link is still fetched once, and its calls ask for a reload.
  {
    /** @type {string[]} */
    const errors = [];
    let reads = 0;
    let said = { keep: "", ready: "" };
    await withPage(browser, "older runtime", async (old) => {
      old.on("pageerror", (error) => errors.push(String(error).slice(0, 200)));
      await old.goto(base);
      said = await old.evaluate(async () => {
        const runtime = /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src$="/corten.js"]')).src;
        await (await import(runtime)).ready;
        // What a runtime from before the slot leaves: no slot, and its element defined.
        delete (/** @type {any} */ (globalThis))[Symbol.for("corten.runtime")];
        const second = await import(`${runtime}?older`);
        /** @param {() => unknown} call */
        const message = async (call) => {
          try {
            await call();
            return "no error";
          } catch (error) {
            return String(error);
          }
        };
        return { keep: await message(() => second.keep(() => ({}))), ready: await message(() => second.ready) };
      });
      old.on("request", (r) => new URL(r.url()).pathname === "/alerts" && r.headers()["corten"] === "nav" && reads++);
      await old.evaluate(() => {
        const link = document.createElement("a");
        link.id = "to-alerts-older";
        link.href = "/alerts";
        link.textContent = "Alerts";
        /** @type {HTMLElement} */ (document.querySelector("main")).prepend(link);
      });
      await old.click("#to-alerts-older");
      await old.waitForURL(`${base}/alerts`, { timeout: 5000 });
      await old.waitForTimeout(500);
    });
    const reload = (/** @type {string} */ text) => text.includes("reload the page");
    check(
      "beside a runtime from before the slot, a second does nothing and its calls ask for a reload",
      reload(said.keep) && reload(said.ready) && reads === 1 && errors.length === 0,
      `${JSON.stringify(said)}, reads of /alerts: ${reads}, errors: ${errors.join(" | ")}`,
    );
  }
}
