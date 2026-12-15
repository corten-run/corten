import { base, check } from "./helpers.mjs";

export async function modules(browser, live, page) {
  // A module the network drops twice (the page's module script, then the runtime's import of it)
  // is imported again, so on:connect still runs its handler rather than never.
  {
    const dropped = await browser.newPage();
    let tries = 0;
    let status = null;
    // What happened when, said only when the check fails, so a failure names its cause (#1053).
    /** @type {string[]} */
    const seen = [];
    const started = Date.now();
    dropped.on("console", (m) => m.type() === "error" && seen.push(`${Date.now() - started} ms: ${m.text().slice(0, 200)}`));
    try {
      await dropped.route(
        (url) => url.pathname.endsWith("/scripts/live_prices.js"),
        (route) => {
          tries += 1;
          seen.push(`${Date.now() - started} ms: request ${tries} (${route.request().resourceType()})`);
          return tries <= 2 ? route.abort("internetdisconnected") : route.continue();
        },
      );
      await dropped.goto(base);
      // The script tag fails, then the runtime's import; it is tried again 0.5 s after the import fails.
      await dropped.waitForSelector(`${live}[data-status="live"]`, { timeout: 15_000 }).catch(() => {});
      status = await dropped.getAttribute(live, "data-status");
    } finally {
      await dropped.close();
    }
    const imported = status === "live" && tries > 2;
    check("a script module whose first two requests fail is imported again, and its on:connect handler runs", imported, `${status}, ${tries} requests${imported ? "" : `: ${seen.join("; ")}`}`);
  }
  // Corten's own modules retry the same way. Fail the format module until the runtime's import
  // rejects: a browser can make multiple requests before rejecting it. Measure the wait from
  // that failure, after which the on:connect handler that takes a format can run.
  {
    const refused = await browser.newPage();
    let failedAt;
    let retriedAt;
    let requests = 0;
    let status = null;
    try {
      refused.on("console", (m) => {
        if (m.type() === "error" && /^corten: script module .*\/corten-format\.js did not load/.test(m.text())) failedAt ??= performance.now();
      });
      await refused.route(
        (url) => url.pathname.endsWith("/scripts/corten-format.js"),
        (route) => {
          requests++;
          if (failedAt === undefined) return route.fulfill({ status: 503, body: "Service Unavailable" });
          retriedAt ??= performance.now();
          return route.continue();
        },
      );
      await refused.goto(base);
      await refused.waitForSelector(`${live}[data-status="live"]`, { timeout: 15_000 }).catch(() => {});
      status = await refused.getAttribute(live, "data-status");
    } finally {
      await refused.close();
    }
    const gap = failedAt !== undefined && retriedAt !== undefined ? retriedAt - failedAt : -1;
    check(
      "a format module that failed to import is asked for again after its wait, and the on:connect handler that takes a format runs",
      status === "live" && requests > 2 && gap >= 400,
      `${status}, ${requests} requests, ${Math.round(gap)} ms between import failure and retry`,
    );
  }
  // A link from a page with no fields to one with them: the swapped-in page waits for the field
  // module, which the runtime imports, so the first change runs its handler.
  {
    const linked = await browser.newPage();
    let filled = "";
    let stayed = false;
    let waited = false;
    let release = () => {};
    const held = new Promise((resolve) => (release = () => resolve(undefined)));
    try {
      await linked.route((url) => url.pathname.endsWith("/scripts/corten-field.js"), async (route) => {
        await held;
        await route.continue();
      });
      // /news has another shell key, so that link reloads the document and can expose the control
      // before its first-page scripts run. This case needs a swap, not a full load's readiness.
      await linked.goto(`${base}/smoke/quoted`);
      await linked.evaluate(() => {
        /** @type {any} */ (window).__fieldsDocument = true;
        document.addEventListener("corten:module", (event) => {
          if (/** @type {CustomEvent} */ (event).detail.name === "ship_form") /** @type {any} */ (window).__fieldsHandlerReady = true;
        });
        document.querySelector("main")?.insertAdjacentHTML("afterbegin", __html('<a id="to-fields" href="/smoke/fields">Fields</a>'));
      });
      const requested = linked.waitForRequest((r) => new URL(r.url()).pathname.endsWith("/scripts/corten-field.js"));
      const following = linked.click("#to-fields").then(() => null, (error) => error);
      await requested;
      // The handler's own module has run, so only its held field dependency can hold the swap.
      await linked.waitForFunction(() => /** @type {any} */ (window).__fieldsHandlerReady, undefined, { polling: 100 });
      waited = await linked.evaluate(() => !!/** @type {any} */ (window).__fieldsDocument && !document.querySelector("#ship-form select"));
      release();
      const error = await following;
      if (error) throw error;
      await linked.waitForSelector("#ship-form select", { timeout: 5000 });
      await linked.selectOption('#ship-form select[name="service"]', "air");
      filled = await linked
        .waitForFunction(() => document.querySelector("#ship-form output")?.textContent || null, undefined, { timeout: 5000 })
        .then((h) => h.jsonValue().then(String), () => "");
      stayed = await linked.evaluate(() => !!/** @type {any} */ (window).__fieldsDocument);
    } finally {
      release();
      await linked.close();
    }
    check("a link to a page whose handlers take a field loads the field module, and the first change runs its handler", waited && stayed && filled.startsWith("select,"), `waited: ${waited}, same document: ${stayed}, ${filled}`);
  }
  // The field module answered 503 while a link brings its page in (the page's preload of it and
  // the runtime's import): the swap goes ahead, a change then gets the browser's default, and once
  // the module is let through, a change after the wait asks for it again and a later one runs the
  // handler.
  {
    const refused = await browser.newPage();
    /** @type {[number, number, string][]} */
    const at = [];
    let open = false;
    let first = "";
    let later = "";
    try {
      await refused.route(
        (url) => url.pathname.endsWith("/scripts/corten-field.js"),
        (route) => {
          at.push([Date.now(), open ? 200 : 503, route.request().resourceType()]);
          return open ? route.continue() : route.fulfill({ status: 503, body: "Service Unavailable" });
        },
      );
      await refused.goto(`${base}/news`);
      await refused.evaluate(() => document.querySelector("main")?.insertAdjacentHTML("afterbegin", __html('<a id="to-fields" href="/smoke/fields">Fields</a>')));
      await refused.click("#to-fields");
      await refused.waitForSelector("#ship-form select", { timeout: 5000 });
      const output = () => refused.evaluate(() => document.querySelector("#ship-form output")?.textContent ?? "");
      await refused.selectOption('#ship-form select[name="service"]', "air");
      await refused.waitForTimeout(200);
      first = await output();
      open = true;
      for (let i = 0, deadline = Date.now() + 8000; !later && Date.now() < deadline; i += 1) {
        await refused.selectOption('#ship-form select[name="service"]', i % 2 ? "air" : "ground");
        await refused.waitForTimeout(250);
        later = await output();
      }
    } finally {
      await refused.close();
    }
    const loaded = at.findIndex(([, status]) => status === 200);
    const gap = loaded > 0 ? at[loaded][0] - at[loaded - 1][0] : -1;
    check(
      "a field module answered 503 gives a change the browser's default, is asked for again after its wait, and a later change runs the handler",
      first === "" && later.startsWith("select,") && gap >= 400,
      `first change: "${first}", later: "${later}", requests: ${at.map(([when, status, type]) => `${type} ${status} at ${when - (at[0]?.[0] ?? 0)} ms`).join(", ")}`,
    );
  }

  // A module at the top of the static directory (static/linked.js) that imports corten/views and
  // corten gets them by URL, with no import map: the same modules the page's own scripts import,
  // not a bare name the browser refuses (a bare `views.js` is one).
  const linked = await page.evaluate(async () => {
    const scripts = new URL(/** @type {HTMLMetaElement} */ (document.querySelector('meta[name="corten-scripts"]')).content, location.href);
    const runtimeUrl = [...document.querySelectorAll('script[type="module"]')].map((s) => /** @type {HTMLScriptElement} */ (s).src).find((src) => /\/corten\/[^/]+\/corten\.js$/.test(src));
    try {
      const top = await import(new URL("../linked.js", scripts).href);
      const views = await import(new URL("../views.js", scripts).href);
      const runtime = await import(runtimeUrl ?? "");
      const same = (/** @type {Record<string, unknown>} */ a, /** @type {Record<string, unknown>} */ b) =>
        Object.keys(b).length > 0 && Object.keys(b).every((name) => a[name] === b[name]);
      return { views: same(top.views, views), runtime: same(top.runtime, runtime), error: "" };
    } catch (error) {
      return { views: false, runtime: false, error: String(error) };
    }
  });
  check(
    "a module at the top of the static directory imports corten/views and corten by URL, the page's own modules",
    linked.views && linked.runtime,
    JSON.stringify(linked),
  );

  // A second copy of the runtime on a page (a script imported after a deploy that changed the
  // runtime names the new one's URL) loads and does nothing: no second Trusted Types policy, no
  // second `<corten-live>`, and a link the page follows is fetched once, by the first runtime.
  {
    const twice = await browser.newPage();
    /** @type {string[]} */
    const errors = [];
    // The runtime's own errors (a second policy of its name, a second element definition), not the network's.
    twice.on("console", (m) => m.type() === "error" && /corten|polic/i.test(m.text()) && errors.push(m.text().slice(0, 200)));
    twice.on("pageerror", (error) => errors.push(String(error).slice(0, 200)));
    let reads = 0;
    let second = { error: "not run", running: false };
    let arrived = "";
    try {
      await twice.goto(base);
      second = await twice.evaluate(async () => {
        const runtime = /** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src$="/corten.js"]')).src;
        try {
          await (await import(runtime)).ready;
          // Another URL is another module: it runs again, as a deploy's new runtime would.
          await import(`${runtime}?second`);
          return { error: "", running: Boolean(/** @type {any} */ (globalThis)[Symbol.for("corten.runtime")]) };
        } catch (error) {
          return { error: String(error), running: false };
        }
      });
      twice.on("request", (r) => new URL(r.url()).pathname === "/alerts" && r.headers()["corten"] === "nav" && reads++);
      await twice.evaluate(() => {
        const link = document.createElement("a");
        link.id = "to-alerts-twice";
        link.href = "/alerts";
        link.textContent = "Alerts";
        /** @type {HTMLElement} */ (document.querySelector("main")).prepend(link);
      });
      await twice.click("#to-alerts-twice");
      await twice.waitForURL(`${base}/alerts`, { timeout: 5000 }).catch(() => {});
      // Time for a second runtime's fetch of the same link to be sent, were there one.
      await twice.waitForTimeout(500);
      arrived = new URL(twice.url()).pathname;
    } finally {
      await twice.close();
    }
    check(
      "a second runtime on the page does nothing: it loads with no error, and a link is fetched once",
      second.error === "" && second.running && reads === 1 && arrived === "/alerts" && errors.length === 0,
      `${JSON.stringify(second)}, reads of /alerts: ${reads}, at: ${arrived}, errors: ${errors.join(" | ")}`,
    );
  }

  const prices =() => page.$$eval('[data-ref="price"]', (cells) => cells.map((c) => c.textContent));
  const before = await prices();
  await page.waitForFunction((b) => JSON.stringify([...document.querySelectorAll('[data-ref="price"]')].map((c) => c.textContent)) !== b, JSON.stringify(before), { timeout: 4000 }).catch(() => {});
  check("live patches update prices", JSON.stringify(await prices()) !== JSON.stringify(before), `${before.join(", ")} -> ${(await prices()).join(", ")}`);
  return { prices };
}
