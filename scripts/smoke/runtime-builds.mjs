import { driverStep, base, check, withPage } from "./helpers.mjs";

/**
 * Which build of the runtime a page loads (`corten::script::Runtime`). A page that says
 * `<Corten handlers />` gets the handlers runtime: its handlers, `keep()`, views, typed events and
 * a module beside its script work, under the page's CSP, and it cannot reach the rest, which it
 * never fetches. Its links and forms, written with it or made by a script, do what the browser
 * does without the runtime: a whole page load or a document submit. A second build of the runtime
 * a script loads beside the first runs nothing, and its `keep()` and `ready` are the first's. A
 * mark only the whole runtime acts on that the server did not see (a component's own attribute,
 * raw HTML) has the handlers runtime hand the page to the whole one, and an inline script that
 * imports the handlers runtime on a page that loads the whole one works before or after it. A page
 * with a form that says `<Corten />` gets the whole runtime, which takes a form a script submits in
 * the very turn it joins the page.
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
    await driverStep("runtimeBuilds: page: click", page.getByRole("button", { name: "Add" }).click(), 30_000);
    await driverStep("runtimeBuilds: page: click", page.getByRole("button", { name: "Add" }).click(), 30_000);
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
    // A script that loads the whole runtime as well: it runs nothing beside the one already there,
    // and its keep() and ready are that one's.
    const second = await page.evaluate(async () => {
      const handlers = /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src^="/corten/"]')).src;
      const whole = await import(handlers.replace(/handlers\.js$/, "corten.js"));
      await whole.ready;
      Object.assign(globalThis, { cortenOther: whole });
      const add = /** @type {HTMLButtonElement} */ (document.querySelector("main button"));
      add.click();
      await new Promise((resolve) => setTimeout(resolve, 50));
      const count = /** @type {HTMLOutputElement} */ (document.querySelector("output"));
      let thrown = "";
      try {
        whole.patchRoots();
      } catch (error) {
        thrown = error instanceof Error ? error.message : String(error);
      }
      return { live: customElements.get("corten-live") === undefined, count: count.textContent, same: count.dataset.same, thrown };
    });
    check(
      "a second runtime a script loads beside it runs nothing, and its keep() and ready are the first's",
      second.live && second.count === "3" && second.same === "true",
      JSON.stringify(second),
    );
    check(
      "a call the handlers runtime has no export for says the page loaded it and to write the module's URL in the page's markup",
      second.thrown.includes(
        "this page loaded the handlers-only runtime; write the module's URL with req.asset in the page's markup, not in the handler",
      ),
      second.thrown,
    );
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
    const link = await loads((r) => new URL(r.url()).searchParams.get("form") === "false" && r.method() === "GET", () => driverStep("runtimeBuilds: link: click", page.getByRole("link", { name: "Again" }).click(), 30_000));
    check("its link loads a whole page", link === "document corten: -", link);
    await page.goto(`${base}/smoke/handlers`);
    const form = await loads((r) => new URL(r.url()).searchParams.get("form") === "false", () => driverStep("runtimeBuilds: form: click", page.getByRole("button", { name: "Send" }).click(), 30_000));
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
    // That load is still on its way once its request is sent: the next visit waits for it, or the
    // browser drops the visit for it.
    const arrived = await page.waitForURL((url) => url.searchParams.has("sent"), { timeout: 5000 }).then(
      () => true,
      () => false,
    );
    check("that answer becomes the page", arrived, page.url());
    // A form a script copies from a template, whose submit key the server left empty so that each
    // copy is a submission of its own: the handlers runtime fills it as the form is sent, so the
    // post is not refused for an empty key (a 422).
    await page.goto(`${base}/smoke/handlers`);
    await page.evaluate(`(${runtimeOf})().then((corten) => corten.ready)`);
    await driverStep("runtimeBuilds: page: click", page.getByRole("button", { name: "Copy the form" }).click(), 30_000);
    const postOf = (/** @type {import("@playwright/test").Request} */ r) => r.method() === "POST" && new URL(r.url()).pathname === "/smoke/handlers";
    const posted = page.waitForRequest(postOf, { timeout: 5000 }).catch(() => null);
    const replied = page.waitForResponse((r) => postOf(r.request()), { timeout: 5000 }).catch(() => null);
    await driverStep("runtimeBuilds: page: click", page.getByRole("button", { name: "Post the copy" }).click(), 30_000);
    const [post, answer] = await Promise.all([posted, replied]);
    const key = new URLSearchParams(post?.postData() ?? "").get("submit") ?? "";
    await page.waitForURL((url) => url.searchParams.get("sent") === "true", { timeout: 5000 });
    const shown = await driverStep("runtimeBuilds: shown: count", page.getByText("Sent", { exact: true }).count());
    check(
      "a form a script copies from a template there posts the submit key the handlers runtime filled, and is not refused",
      /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(key) && [302, 303].includes(answer?.status() ?? 0) && shown === 1,
      `key ${key || "(empty)"}, answered ${answer?.status() ?? "nothing"}, "Sent" shown ${shown}`,
    );
  });
  await handedOver(browser);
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

/**
 * A mark only the whole runtime acts on that the server did not see as it rendered a page that
 * says `<Corten handlers />` (a component's own `data-corten-read-again`, a `<corten-live>` written
 * as raw HTML): the handlers runtime finds it as it starts and hands the page to the whole runtime,
 * which acts on it, and the page's handlers keep working. And an inline script that imports the
 * handlers runtime by its URL on a page given the whole runtime (a live fragment it draws), run after
 * that runtime or before it:
 * either way the whole runtime runs the page, and the script's `keep()` and `ready` are its.
 * @param {import("@playwright/test").Browser} browser
 */
async function handedOver(browser) {
  /**
   * Opens `query` on the handlers page and waits for the page's own runtime's `ready`.
   * @param {import("@playwright/test").Page} page @param {string} query
   */
  const open = async (page, query) => {
    /** @type {string[]} */
    const scripts = [];
    /** @type {string[]} */
    const problems = [];
    page.on("request", (r) => r.resourceType() === "script" && scripts.push(new URL(r.url()).pathname));
    page.on("console", (m) => m.type() === "error" && problems.push(m.text().slice(0, 200)));
    page.on("pageerror", (e) => problems.push(String(e).slice(0, 200)));
    await page.goto(`${base}/smoke/handlers?${query}`);
    await page.waitForFunction(() => customElements.get("corten-live") !== undefined, null, { timeout: 5000 });
    const runtimes = scripts.filter((path) => /^\/corten\/[^/]+\/(corten|handlers)\.js$/.test(path)).map((path) => path.split("/").pop());
    return { runtimes: runtimes.sort().join(), problems };
  };
  /** @param {import("@playwright/test").Page} page */
  const bumped = async (page) => {
    await driverStep("handedOver: bumped: click", page.getByRole("button", { name: "Add" }).click(), 30_000);
    await driverStep("handedOver: bumped: click", page.getByRole("button", { name: "Add" }).click(), 30_000);
    await page.waitForFunction(() => document.querySelector("output")?.textContent === "2", null, { timeout: 5000 });
    return page.evaluate(() => {
      const count = /** @type {HTMLOutputElement} */ (document.querySelector("output"));
      return { count: count.textContent, same: count.dataset.same ?? "-", rows: [...document.querySelectorAll("main li")].length };
    });
  };
  await withPage(browser, "handed over: a component's own read-again mark", async (page) => {
    const opened = await open(page, "again=true");
    check(
      "a handlers page with a component's own data-corten-read-again loads the whole runtime after the handlers one, which hands the page to it",
      opened.runtimes === "corten.js,handlers.js",
      opened.runtimes || "no runtime",
    );
    // Before the page is read again (in two seconds), which draws it anew.
    await driverStep("handedOver: page: click", page.getByRole("button", { name: "Add" }).click(), 30_000);
    const count = await driverStep("handedOver: count: textContent", page.locator("main output").first().textContent(), 30_000);
    check("its handler runs there", count === "1", `${count}; ${opened.problems.join("; ")}`);
    const read = await page.waitForRequest((r) => r.resourceType() === "fetch" && new URL(r.url()).searchParams.get("again") === "true", { timeout: 5000 }).catch(() => null);
    check("the whole runtime reads the page again, as the mark asks", read !== null, read ? read.url() : "no read");
    check("neither runtime reports an error there, nor does the page's CSP", opened.problems.length === 0, opened.problems.join("; "));
  });
  await withPage(browser, "handed over: raw <corten-live>", async (page) => {
    const live = page.waitForRequest((r) => new URL(r.url()).pathname === "/live/trades", { timeout: 5000 }).catch(() => null);
    const opened = await open(page, "live=true");
    check(
      "a handlers page with a <corten-live> written as raw HTML loads the whole runtime after the handlers one, which hands the page to it",
      opened.runtimes === "corten.js,handlers.js",
      opened.runtimes || "no runtime",
    );
    const streamed = await live;
    check("the whole runtime opens the live fragment's stream", streamed !== null, streamed ? streamed.url() : "no stream");
    const drawn = await bumped(page);
    check("its handlers keep their state there", drawn.count === "2" && drawn.rows === 3, JSON.stringify(drawn));
    check("neither runtime reports an error there, nor does the page's CSP", opened.problems.length === 0, opened.problems.join("; "));
  });
  for (const [order, query] of [["after", "whole=true&inline=true"], ["before", "whole=true&inline=true&first=true"]]) {
    await withPage(browser, `inline script with the handlers runtime ${order} the whole one`, async (page) => {
      const opened = await open(page, query);
      await page.waitForFunction(() => document.documentElement.hasAttribute("data-other-ready"), null, { timeout: 5000 });
      const state = await page.evaluate(() => ({
        ready: document.documentElement.hasAttribute("data-other-ready"),
        live: customElements.get("corten-live") !== undefined,
      }));
      check(
        `an inline script that imports the handlers runtime ${order} the runtime of a page given the whole one leaves the page to the whole runtime, and its ready resolves`,
        opened.runtimes === "corten.js,handlers.js" && state.live && state.ready,
        `${opened.runtimes}; ${JSON.stringify(state)}`,
      );
      const drawn = await bumped(page);
      check(`its keep() is the whole runtime's (${order})`, drawn.count === "2" && drawn.same === "true", JSON.stringify(drawn));
      check(`neither runtime reports an error there, nor does the page's CSP (${order})`, opened.problems.length === 0, opened.problems.join("; "));
    });
  }
}
