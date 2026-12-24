import { readFile } from "node:fs/promises";
import { driverStep, reportChecksAfter, withPage, check, skip } from "./helpers.mjs";

/**
 * A page for a caller no layout draws (`Identify::IN_LAYOUT`) beside public ones: it is asked for
 * once and swapped in, and the next page for someone else loads in full, with nothing the first
 * person typed.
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
      const cart = path === "/cart";
      const shell = cart ? `${key}.${hashes[who]}` : key;
      const body = cart
        ? `<h1>Cart of ${who}</h1><form method="post" action="/cart"><input name="note"></form>`
        : `<h1>${path}</h1>`;
      return route.fulfill({
        contentType: "text/html",
        headers: { "corten-shell": shell, "cache-control": "no-store", ...(nav ? { "corten-page": "1" } : {}) },
        body: nav ? body : `<!doctype html><title>Shop</title><meta name="corten-shell" content="${shell}"><script type="module" src="/runtime.js"></script>
          <nav><a href="/" data-no-prefetch>Shop</a> <a href="/cart" data-no-prefetch>Cart</a> <a href="/about" data-no-prefetch>About</a></nav><main>${body}</main>`,
      });
    });
    const names = [
      "a public page and a caller's no layout draws swap, each asked for once",
      "Back to one's own page brings back what one typed",
      "a page for someone else loads in full after public pages, without what the last person typed",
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
    asked.length = 0;
    await mark();
    await go("Cart", "Cart of ada");
    await driverStep("outsideCallers: page: fill", page.locator("input").fill("for ada"), 30_000);
    await go("About", "/about");
    const swapped = await seen();
    report(names[0], swapped.kept && swapped.asked === "nav /cart,nav /about" && !errors.length, JSON.stringify({ swapped, errors }));
    await back("Cart of ada");
    const own = await seen();
    report(names[1], own.kept && own.note === "for ada" && !errors.length, JSON.stringify({ own, errors }));
    await go("About", "/about");
    await seen();
    who = "ben";
    await back("Cart of ben");
    const other = await seen();
    report(names[2], !other.kept && other.note === "" && other.asked === "nav /cart,load /cart" && !errors.length, JSON.stringify({ other, errors }));
    await mark();
    who = "ada";
    await go("Cart", "Cart of ada");
    const next = await seen();
    report(names[3], !next.kept && next.asked === "nav /cart,load /cart" && !errors.length, JSON.stringify({ next, errors }));
  }), output);
}
