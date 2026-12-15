import { base, check, withPage } from "./helpers.mjs";

/**
 * Which build of the runtime a page loads (`corten::script::Runtime`). A page that says
 * `<Corten handlers />` gets the handlers runtime: its handlers and `keep()` work, under the page's
 * CSP, and it cannot reach the rest, which it never fetches. A link or a form a script makes there
 * does what the browser does without the runtime, a whole page load, rather than being missed by a
 * runtime that loads late. A page with a form says `<Corten />` and gets the whole runtime, which
 * takes a form a script submits in the very turn it joins the page.
 * @param {import("@playwright/test").Browser} browser
 */
export async function runtimeBuilds(browser) {
  await withPage(browser, "handlers runtime", async (page) => {
    /** @type {string[]} */
    const scripts = [];
    /** @type {string[]} */
    const problems = [];
    page.on("request", (r) => r.resourceType() === "script" && scripts.push(new URL(r.url()).pathname));
    page.on("console", (m) => m.type() === "error" && problems.push(m.text().slice(0, 200)));
    page.on("pageerror", (e) => problems.push(String(e).slice(0, 200)));
    await page.goto(`${base}/smoke/handlers`);
    await page.evaluate(() => import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src^="/corten/"]')).src).then((corten) => corten.ready));
    const runtimes = scripts.filter((path) => /^\/corten\/[^/]+\/(corten|handlers|part)\.js$/.test(path));
    check(
      "a page that says <Corten handlers /> loads the handlers runtime and nothing of the rest",
      runtimes.length === 1 && runtimes[0].endsWith("/handlers.js"),
      runtimes.join() || "no runtime",
    );
    await page.getByRole("button", { name: "Add" }).click();
    await page.getByRole("button", { name: "Add" }).click();
    const count = await page.locator("output").textContent();
    check("its handler runs and keeps its component's state", count === "2", `${count}; ${problems.join("; ")}`);
    const reach = await page.evaluate(async () => ({
      exports: Object.keys(await import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src^="/corten/"]')).src)).sort().join(),
      live: customElements.get("corten-live") === undefined,
    }));
    check(
      "it cannot reach the rest: corten exports only keep and ready, and <corten-live> is not defined",
      reach.exports === "keep,ready" && reach.live,
      JSON.stringify(reach),
    );
    check("the page's CSP allows its runtime and its scripts", problems.length === 0, problems.join("; "));
    // A form a script makes and submits as it joins the page is the browser's: a whole page load.
    const sent = page.waitForRequest((r) => new URL(r.url()).searchParams.has("sent"), { timeout: 5000 }).catch(() => null);
    await page.evaluate(() => {
      const form = document.createElement("form");
      form.setAttribute("data-patch", "");
      const button = document.createElement("button");
      button.name = "sent";
      button.value = "1";
      form.append(button);
      document.body.append(form);
      form.requestSubmit(button);
    });
    const submitted = await sent;
    check(
      "a form a script submits there loads its answer as a page, as without the runtime",
      submitted?.resourceType() === "document" && !submitted.headers()["corten"],
      submitted ? `${submitted.resourceType()} corten: ${submitted.headers()["corten"] ?? "-"}` : "nothing sent",
    );
  });
  await withPage(browser, "whole runtime with a form", async (page) => {
    /** @type {string[]} */
    const scripts = [];
    page.on("request", (r) => r.resourceType() === "script" && scripts.push(new URL(r.url()).pathname));
    await page.goto(`${base}/smoke/handlers?form=true`);
    await page.evaluate(() => import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src^="/corten/"]')).src).then((corten) => corten.ready));
    const runtimes = scripts.filter((path) => /^\/corten\/[^/]+\/(corten|handlers)\.js$/.test(path));
    check("a page with a form loads the whole runtime", runtimes.length === 1 && runtimes[0].endsWith("/corten.js"), runtimes.join() || "no runtime");
    // The form #3294's lazy load missed: one a script makes and submits in the same turn.
    const sent = page.waitForRequest((r) => new URL(r.url()).searchParams.has("sent"), { timeout: 5000 }).catch(() => null);
    await page.evaluate(() => {
      const form = document.createElement("form");
      form.setAttribute("data-patch", "");
      const button = document.createElement("button");
      button.name = "sent";
      button.value = "1";
      form.append(button);
      document.body.append(form);
      form.requestSubmit(button);
    });
    const submitted = await sent;
    check(
      "there the runtime sends a form a script submits as it joins the page",
      submitted?.resourceType() === "fetch" && submitted.headers()["corten"] === "action",
      submitted ? `${submitted.resourceType()} corten: ${submitted.headers()["corten"] ?? "-"}` : "nothing sent",
    );
  });
}
