import { base, check, withPage } from "./helpers.mjs";

/**
 * Which build of the runtime a page loads (`corten::script::Runtime`). A page that says
 * `<Corten handlers />` gets the handlers runtime: its handlers, `keep()`, views, typed events and
 * a module beside its script work, under the page's CSP, and it cannot reach the rest, which it
 * never fetches. Its links and forms, written with it or made by a script, do what the browser
 * does without the runtime: a whole page load or a document submit. A second build of the runtime
 * a script loads beside the first does nothing. A page with a form that says `<Corten />` gets the
 * whole runtime, which takes a form a script submits in the very turn it joins the page.
 * @param {import("@playwright/test").Browser} browser
 */
export async function runtimeBuilds(browser) {
  const runtimeOf = () => import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src^="/corten/"]')).src);
  await withPage(browser, "handlers runtime", async (page) => {
    /** @type {string[]} */
    const scripts = [];
    /** @type {string[]} */
    const problems = [];
    /** @type {Map<string, number>} */
    const answered = new Map();
    page.on("request", (r) => r.resourceType() === "script" && scripts.push(new URL(r.url()).pathname));
    page.on("response", (r) => answered.set(new URL(r.url()).pathname, r.status()));
    page.on("console", (m) => m.type() === "error" && problems.push(m.text().slice(0, 200)));
    page.on("pageerror", (e) => problems.push(String(e).slice(0, 200)));
    await page.goto(`${base}/smoke/handlers`);
    await page.evaluate(`(${runtimeOf})().then((corten) => corten.ready)`);
    const runtimes = scripts.filter((path) => /^\/corten\/[^/]+\/(corten|handlers|part)\.js$/.test(path));
    check(
      "a page that says <Corten handlers /> loads the handlers runtime and nothing of the rest",
      runtimes.length === 1 && runtimes[0].endsWith("/handlers.js"),
      runtimes.join() || "no runtime",
    );
    await page.getByRole("button", { name: "Add" }).click();
    await page.getByRole("button", { name: "Add" }).click();
    const drawn = await page.evaluate(() => ({
      count: document.querySelector("output")?.textContent,
      rows: [...document.querySelectorAll("main li")].map((li) => li.textContent).join(),
      heard: document.querySelector('output[aria-label="Heard"]')?.textContent,
    }));
    check(
      "its handler keeps its state, draws rows from a view and says a typed event the page hears through a module beside it",
      drawn.count === "2" && drawn.rows === "0,1,2" && drawn.heard === "4",
      `${JSON.stringify(drawn)}; ${problems.join("; ")}`,
    );
    const beside = [...answered].filter(([path]) => path.includes("/corten-handlers/"));
    check(
      "its scripts come from corten-handlers/, a module that imports nothing from Corten included",
      beside.some(([path, status]) => path.endsWith("/scripts/handlers_only.js") && status === 200) &&
        beside.some(([path, status]) => path.endsWith("/scripts/handlers_twice.js") && status === 200),
      beside.map(([path, status]) => `${path} ${status}`).join("; ") || "none",
    );
    const reach = await page.evaluate(`(${runtimeOf})().then(async (corten) => ({
      exports: Object.keys(corten).sort().join(),
      live: customElements.get("corten-live") === undefined,
    }))`);
    check(
      "it cannot reach the rest: corten exports only keep and ready, and <corten-live> is not defined",
      reach.exports === "keep,ready" && reach.live,
      JSON.stringify(reach),
    );
    // A script that loads the whole runtime as well: it does nothing beside the one already there.
    const second = await page.evaluate(async () => {
      const handlers = /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src^="/corten/"]')).src;
      await import(handlers.replace(/handlers\.js$/, "corten.js"));
      const add = /** @type {HTMLButtonElement} */ (document.querySelector("main button"));
      add.click();
      await new Promise((resolve) => setTimeout(resolve, 50));
      return { live: customElements.get("corten-live") === undefined, count: document.querySelector("output")?.textContent };
    });
    check("a second runtime a script loads beside it does nothing", second.live && second.count === "3", JSON.stringify(second));
    check("the page's CSP allows its runtime and its scripts", problems.length === 0, problems.join("; "));
    // Its own link and form, and a form a script makes and submits as it joins the page, are the
    // browser's: a whole page load.
    /** @param {(r: import("@playwright/test").Request) => boolean} sent @param {() => Promise<unknown>} act */
    const loads = async (sent, act) => {
      const request = page.waitForRequest(sent, { timeout: 5000 }).catch(() => null);
      await act();
      const r = await request;
      return r ? `${r.resourceType()} corten: ${r.headers()["corten"] ?? "-"}` : "nothing sent";
    };
    const link = await loads((r) => new URL(r.url()).searchParams.get("form") === "false" && r.method() === "GET", () => page.getByRole("link", { name: "Again" }).click());
    check("its link loads a whole page", link === "document corten: -", link);
    await page.goto(`${base}/smoke/handlers`);
    const form = await loads((r) => new URL(r.url()).searchParams.get("form") === "false", () => page.getByRole("button", { name: "Send" }).click());
    check("its form submits as a document", form === "document corten: -", form);
    await page.goto(`${base}/smoke/handlers`);
    await page.evaluate(`(${runtimeOf})().then((corten) => corten.ready)`);
    const made = await loads((r) => new URL(r.url()).searchParams.has("sent"), () =>
      page.evaluate(() => {
        const form = document.createElement("form");
        form.setAttribute("data-patch", "");
        const button = document.createElement("button");
        button.name = "sent";
        button.value = "1";
        form.append(button);
        document.body.append(form);
        form.requestSubmit(button);
      }),
    );
    check("a form a script submits there loads its answer as a page, as without the runtime", made === "document corten: -", made);
  });
  await withPage(browser, "whole runtime with a form", async (page) => {
    /** @type {string[]} */
    const scripts = [];
    /** @type {string[]} */
    const problems = [];
    page.on("request", (r) => r.resourceType() === "script" && scripts.push(new URL(r.url()).pathname));
    page.on("console", (m) => m.type() === "error" && problems.push(m.text().slice(0, 200)));
    page.on("pageerror", (e) => problems.push(String(e).slice(0, 200)));
    await page.goto(`${base}/smoke/handlers?form=true`);
    await page.evaluate(`(${runtimeOf})().then((corten) => corten.ready)`);
    const runtimes = scripts.filter((path) => /^\/corten\/[^/]+\/(corten|handlers)\.js$/.test(path));
    check("a page with a form loads the whole runtime", runtimes.length === 1 && runtimes[0].endsWith("/corten.js"), runtimes.join() || "no runtime");
    // The handlers runtime a script loads beside it does nothing either: the form below is still
    // the whole runtime's alone.
    await page.evaluate(async () => {
      const whole = /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src^="/corten/"]')).src;
      await import(whole.replace(/corten\.js$/, "handlers.js"));
    });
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
      "there the runtime sends a form a script submits as it joins the page, with the handlers runtime loaded beside it",
      submitted?.resourceType() === "fetch" && submitted.headers()["corten"] === "action",
      submitted ? `${submitted.resourceType()} corten: ${submitted.headers()["corten"] ?? "-"}` : "nothing sent",
    );
    check("neither runtime reports an error there, nor does the page's CSP", problems.length === 0, problems.join("; "));
  });
}
