import { readFile } from "node:fs/promises";
import { driverStep, reportChecksAfter, withPage, check, skip } from "./helpers.mjs";

/**
 * A page for a caller no layout draws (`Identify::IN_LAYOUT`) beside public ones: it is asked for
 * once and swapped in, and the next page for someone else loads in full. What was typed goes back
 * into a page only where the same one was asking all the while.
 * @param {import("@playwright/test").Browser} browser @param {typeof check} [output] @param {Buffer | string} [bundle]
 */
export async function outsideCallers(browser, output = check, bundle) {
  const origin = "http://127.0.0.1";
  const runtime = bundle ?? await readFile(new URL("../../crates/corten/js/dist/corten.js", import.meta.url));
  const key = "00000000000000aa";
  /** Who asks, and their hash as the server writes it after the key. */
  let who = "ada";
  const hashes = /** @type {Record<string, string>} */ ({ ada: "000000000000000a", ben: "000000000000000b" });
  /** @type {string[]} */
  const asked = [];
  /** @type {string[]} */
  const errors = [];
  await reportChecksAfter((report) => withPage(browser, "callers no layout draws", async (page) => {
    page.on("pageerror", (error) => errors.push(error.message));
    await page.route("**/*", (route) => {
      const request = route.request();
      const { origin: from, pathname: path } = new URL(request.url());
      if (from !== origin) return route.abort();
      if (path === "/runtime.js") return route.fulfill({ contentType: "text/javascript", body: runtime });
      if (path === "/favicon.ico") return route.fulfill({ status: 204 });
      const nav = request.headers().corten === "nav";
      asked.push(`${nav ? "nav" : "load"} ${path}`);
      const own = path === "/cart" || path === "/orders";
      const shell = own ? `${key}.${hashes[who]}` : key;
      const body = `<h1>${own ? `${path} of ${who}` : path}</h1><form method="post"><input name="note"></form>`;
      return route.fulfill({
        contentType: "text/html",
        headers: { "corten-shell": shell, "cache-control": "no-store", ...(nav ? { "corten-page": "1" } : {}) },
        body: nav ? body : `<!doctype html><title>Shop</title><meta name="corten-shell" content="${shell}"><script type="module" src="/runtime.js"></script>
          <nav><a href="/" data-no-prefetch>Shop</a> <a href="/cart" data-no-prefetch>Cart</a> <a href="/orders" data-no-prefetch>Orders</a> <a href="/contact" data-no-prefetch>Contact</a> <a href="/about" data-no-prefetch>About</a></nav><main>${body}</main>`,
      });
    });
    const names = [
      "a public page and a caller's no layout draws swap, each asked for once",
      "Back between one person's pages, and between public ones, brings back what was typed",
      "a page for someone else loads in full after public pages, without what the last person typed",
      "what was typed on a public page is not there after a page for someone, whoever asked for it",
      "signing in as someone else on a caller's page loads in full",
    ];
    await page.goto(`${origin}/`);
    if (!(await page.evaluate(() => "navigation" in window))) {
      for (const name of names) skip(name, "no Navigation API");
      return;
    }
    const mark = () => page.evaluate(() => { /** @type {any} */ (window).__kept = true; });
    const go = async (/** @type {string} */ link, /** @type {string} */ title) => {
      await driverStep("outsideCallers: page: click", page.getByRole("link", { name: link, exact: true }).click(), 30_000);
      await page.waitForFunction((title) => document.querySelector("main h1")?.textContent === title, title);
    };
    const back = async (/** @type {string} */ title) => {
      await page.evaluate(() => { history.back(); });
      await page.waitForFunction((title) => document.querySelector("main h1")?.textContent === title, title);
    };
    const seen = async () => ({
      kept: await page.evaluate(() => /** @type {any} */ (window).__kept === true),
      note: await page.evaluate(() => document.querySelector("input")?.value ?? null),
      asked: asked.splice(0).join(),
    });
    const type = (/** @type {string} */ text) => driverStep("outsideCallers: page: fill", page.locator("input").fill(text), 30_000);
    asked.length = 0;
    await mark();
    await go("Cart", "/cart of ada");
    await go("About", "/about");
    const swapped = await seen();
    report(names[0], swapped.kept && swapped.asked === "nav /cart,nav /about" && !errors.length, JSON.stringify({ swapped, errors }));

    await type("on about");
    await go("Contact", "/contact");
    await back("/about");
    const open = await seen();
    await go("Cart", "/cart of ada");
    await type("for ada");
    await go("Orders", "/orders of ada");
    await back("/cart of ada");
    const own = await seen();
    report(names[1], open.kept && open.note === "on about" && own.kept && own.note === "for ada" && !errors.length, JSON.stringify({ open, own, errors }));

    await go("About", "/about");
    await seen();
    who = "ben";
    await back("/cart of ben");
    const other = await seen();
    report(names[2], !other.kept && other.note === "" && other.asked === "nav /cart,load /cart" && !errors.length, JSON.stringify({ other, errors }));

    // Typed on a public page: by one person who then opened their own, and by one who did not
    // before the next person did. Either way the document has not named a second person yet.
    const notes = [];
    for (const next of ["ada", "ben"]) {
      who = "ada";
      await page.goto(`${origin}/contact`);
      await mark();
      await type("ada's");
      who = next;
      await go("Cart", `/cart of ${next}`);
      who = "ben";
      await back("/contact");
      notes.push(await seen());
    }
    report(names[3], notes.every((state) => state.kept && state.note === "") && !errors.length, JSON.stringify({ notes, errors }));

    who = "ben";
    await go("Cart", "/cart of ben");
    await seen();
    who = "ada";
    await go("Orders", "/orders of ada");
    const next = await seen();
    report(names[4], !next.kept && next.asked === "nav /orders,load /orders" && !errors.length, JSON.stringify({ next, errors }));
  }), output);
}
