// An agent's host draws a tool's view (an MCP App, `agent::Ui::view`): a web host made here with
// the official AppBridge (@modelcontextprotocol/ext-apps), at one origin, and the spec's sandbox
// proxy at another, under the spec's default policy. The host reads the app's endpoint through its
// own origin, which adds the agent's token: the endpoint is not opened to the browser.
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

/** The policy the spec has a host give the sandbox when a view declares no `_meta.ui.csp`. */
export const SPEC_DEFAULT_CSP =
  "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self' data:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'self'";

/** @param {import("node:http").Server} server @returns {Promise<string>} */
const listen = (server) =>
  new Promise((done) =>
    server.listen(0, "127.0.0.1", () => done(`http://127.0.0.1:${/** @type {import("node:net").AddressInfo} */ (server.address()).port}`)),
  );

/**
 * Starts the host and the sandbox proxy: `open(tool, args)` is the host page's URL for a call.
 * @param {string} base the app, as the smoke reaches it @param {string} token an agent's token
 */
export async function startHost(base, token) {
  const bundled = await build({
    entryPoints: [fileURLToPath(new URL("./mcp-host-page.js", import.meta.url))],
    bundle: true,
    write: false,
    format: "esm",
    platform: "browser",
    target: "es2022",
    logLevel: "silent",
  });
  const hostJs = bundled.outputFiles[0]?.text ?? "";
  const sandboxJs = readFileSync(new URL("./mcp-sandbox.js", import.meta.url), "utf8");
  // corten/host as a page gets it: the built module, which does nothing there.
  const pageHostJs = readFileSync(new URL("../../crates/corten/js/dist/host.js", import.meta.url), "utf8");
  const sandbox = createServer((req, res) => {
    if (new URL(req.url ?? "/", "http://sandbox").pathname === "/sandbox.html") {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8", "content-security-policy": SPEC_DEFAULT_CSP });
      res.end('<!doctype html><html><head><style>html,body{margin:0;height:100%}</style></head><body><script src="/sandbox.js"></script></body></html>');
    } else if (req.url === "/sandbox.js") {
      res.writeHead(200, { "content-type": "text/javascript" });
      res.end(sandboxJs);
    } else if (req.url === "/inert.html") {
      // An ordinary page another site frames, whose script imports corten/host and uses it.
      res.writeHead(200, { "content-type": "text/html; charset=utf-8", "content-security-policy": SPEC_DEFAULT_CSP });
      res.end('<!doctype html><html><head><title>Page</title></head><body><script type="module" src="/inert.js"></script></body></html>');
    } else if (req.url === "/inert.js") {
      res.writeHead(200, { "content-type": "text/javascript" });
      res.end(
        'import { call, context, openLink, shown } from "/corten-host.js";\n' +
          "const told = [];\n" +
          'shown("items.get", { input: () => told.push("input"), result: () => told.push("result") });\n' +
          'context(() => told.push("context"));\n' +
          'const refused = await Promise.all([call("items.get", { id: "item_5" }), openLink("/")].map((p) => p.then(() => "resolved", (e) => String(e))));\n' +
          "globalThis.__inert = { told, refused };\n",
      );
    } else if (req.url === "/corten-host.js") {
      res.writeHead(200, { "content-type": "text/javascript" });
      res.end(pageHostJs);
    } else {
      res.writeHead(404).end();
    }
  });
  const host = createServer(async (req, res) => {
    const path = new URL(req.url ?? "/", "http://host").pathname;
    if (path === "/inert") {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
      res.end(
        `<!doctype html><html><head><title>Parent</title></head><body><script>globalThis.__posted = []; addEventListener("message", (e) => __posted.push(e.data));</script><iframe src="${sandboxOrigin}/inert.html"></iframe></body></html>`,
      );
    } else if (path === "/") {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
      res.end('<!doctype html><html><head><title>Host</title></head><body><script type="module" src="/host.js"></script></body></html>');
    } else if (path === "/host.js") {
      res.writeHead(200, { "content-type": "text/javascript" });
      res.end(hostJs);
    } else if (path === "/mcp" && req.method === "POST") {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      const answer = await fetch(`${base}/mcp`, {
        method: "POST",
        headers: { "content-type": "application/json", accept: "application/json, text/event-stream", authorization: `Bearer ${token}` },
        body: Buffer.concat(chunks),
      });
      res.writeHead(answer.status, { "content-type": answer.headers.get("content-type") ?? "application/json" });
      res.end(await answer.text());
    } else {
      res.writeHead(404).end();
    }
  });
  /** @type {string} */
  let sandboxOrigin = "";
  const origins = await Promise.all([listen(host), listen(sandbox)]);
  const hostOrigin = origins[0];
  sandboxOrigin = origins[1];
  return {
    hostOrigin,
    sandboxOrigin,
    /**
     * @param {string} tool @param {object} args @param {boolean} [expose] the view's script sets `__view`
     * @param {boolean} [srcdoc] the proxy loads the view with `srcdoc`, not `document.write`
     */
    open: (tool, args, expose = false, srcdoc = false) =>
      `${hostOrigin}/?${new URLSearchParams({ tool, arguments: JSON.stringify(args), sandbox: `${sandboxOrigin}/sandbox.html${srcdoc ? "?srcdoc" : ""}`, ...(expose ? { expose: "" } : {}) })}`,
    close: () => Promise.all([host, sandbox].map((s) => new Promise((done) => s.close(done)))),
  };
}

/**
 * The view of `items.get` in a host, in one browser: the handshake, the result drawn, a second
 * tool called through the host, the frame's height following the view, a link handed to the host,
 * and nothing the policies refused.
 * @param {import("@playwright/test").Browser} browser
 * @param {string} name the engine, for the checks' names
 * @param {Awaited<ReturnType<typeof startHost>>} host
 * @param {{ id: string, title: string }} item an item the app has
 * @param {(name: string, ok: boolean, detail?: string) => void} check
 */
export async function mcpAppView(browser, name, host, item, check) {
  const context = await browser.newContext();
  try {
    const page = await context.newPage();
    /** @type {string[]} */
    const logged = [];
    // Chromium warns of a frame with both allow-scripts and allow-same-origin, which is the
    // spec's sandbox: the proxy and the view are on an origin of their own, not the host's.
    const spec = (/** @type {string} */ text) => text.includes("allow-scripts and allow-same-origin");
    page.on("console", (m) => (m.type() === "error" || m.type() === "warning") && !spec(m.text()) && logged.push(`${m.type()}: ${m.text()}`));
    page.on("pageerror", (e) => logged.push(`pageerror: ${e.message}`));
    await page.goto(host.open("items.get", { id: item.id }));
    const state = () => page.evaluate(() => /** @type {any} */ (window).__host);
    await page.waitForFunction(() => /** @type {any} */ (window).__host?.initialized || /** @type {any} */ (window).__host?.errors.length, null, { timeout: 10000 }).catch(() => {});
    const started = await state();
    check(`${name}: a host finds the view in the tool's _meta.ui and the view finishes the handshake`, started.initialized && started.resourceUri === "ui://card-market-item-page/item", JSON.stringify(started));

    const proxy = page.frames().find((f) => f.url().startsWith(host.sandboxOrigin));
    const view = proxy?.childFrames()[0];
    if (!proxy || !view) {
      check(`${name}: the view is drawn in the sandbox's inner frame`, false, page.frames().map((f) => f.url()).join(" "));
      return;
    }
    const drawn = await view
      .waitForFunction((title) => document.querySelector("h1")?.textContent === title && document.querySelectorAll("tbody tr").length > 0, item.title, { timeout: 10000 })
      .then(() => true, () => false);
    const shown = await view.evaluate(() => ({
      title: document.querySelector("h1")?.textContent,
      rows: document.querySelectorAll("tbody tr").length,
      theme: document.documentElement.dataset.theme,
      // Read here, not only from a console warning, which only some engines give.
      mode: document.compatMode,
    }));
    check(
      `${name}: the view draws the tool's result, in the host's theme, in standards mode`,
      drawn && shown.theme === "dark" && shown.mode === "CSS1Compat",
      JSON.stringify(shown),
    );

    // The frame is as tall as the view is drawn: the host drew it 40px tall, and the view's first
    // size may already have its rows, so how many sizes it sent is not checked.
    const viewHeight = await view.evaluate(() => Math.ceil(document.documentElement.getBoundingClientRect().height));
    await page
      .waitForFunction((height) => document.querySelector("iframe")?.clientHeight === height, viewHeight, { timeout: 5000 })
      .catch(() => {});
    const heights = await state().then((s) => s.heights);
    const frameHeight = await page.evaluate(() => document.querySelector("iframe")?.clientHeight);
    check(
      `${name}: the host's frame follows the view's size-changed`,
      heights.length > 0 && frameHeight === heights.at(-1) && viewHeight === frameHeight && viewHeight > 40,
      `heights ${heights.join(" ")}; frame ${frameHeight}; view ${viewHeight}`,
    );

    // A price alert: the view calls a second tool through the host.
    await view.fill("input[type=email]", "a@b.c");
    await view.fill("input[inputmode=decimal]", "1");
    await view.click("button");
    const said = await view
      .waitForFunction(() => document.querySelector("[role=status]")?.textContent || null, null, { timeout: 10000 })
      .then((h) => h.jsonValue(), () => "");
    const calls = await state().then((s) => s.calls);
    check(
      `${name}: the view calls alerts.create through the host and shows its answer`,
      calls.join() === "alerts.create" && typeof said === "string" && said.startsWith("Alert set: we will email a@b.c"),
      `${calls.join()}: ${said}`,
    );

    // A link opens through the host, at the app's origin, and the view stays.
    const origin = await view.evaluate(() => document.querySelector('meta[name="corten-origin"]')?.getAttribute("content"));
    await view.click("a");
    await page.waitForFunction(() => /** @type {any} */ (window).__host.links.length > 0, null, { timeout: 5000 }).catch(() => {});
    const links = await state().then((s) => s.links);
    const stayed = await view.evaluate(() => document.querySelector("h1") !== null);
    check(`${name}: a link goes to the host as ui/open-link, resolved at the app's origin`, links.join() === new URL("/", origin ?? "").href && stayed, `${links.join()} (origin ${origin})`);

    // The host tears the view down, and the view answers.
    const torn = await page.evaluate(() => /** @type {any} */ (window).__teardown().then(() => /** @type {any} */ (window).__host.torndown, String));
    check(`${name}: the view answers ui/resource-teardown`, torn === true, String(torn));

    const refused = await proxy.evaluate(() => /** @type {any} */ (window).__refused ?? []);
    const policy = logged.filter((line) => /content.security.policy|refused to|trusted.?type/i.test(line));
    check(
      `${name}: the view runs under its own policy and the sandbox's with nothing refused and no errors`,
      refused.length === 0 && policy.length === 0 && started.errors.length === 0 && logged.length === 0,
      [...refused, ...logged, ...started.errors].join(" | "),
    );
  } finally {
    await context.close();
  }
}

/**
 * The rest of the bridge, in one browser: a failed result and a failed call, the tool's input, a
 * context the host changes, a cancelled call and one the view aborts, the host's ping, a path given
 * to `openLink`, a fragment link, a form's submit and a dialog's, and `corten/host` on an ordinary
 * page another site frames. The view's script exposes what it holds of Corten's (`__view`) where
 * the example has no case of its own.
 * @param {import("@playwright/test").Browser} browser
 * @param {string} name the engine, for the checks' names
 * @param {Awaited<ReturnType<typeof startHost>>} host
 * @param {{ id: string, title: string }} item an item the app has
 * @param {(name: string, ok: boolean, detail?: string) => void} check
 */
export async function mcpAppBridge(browser, name, host, item, check) {
  const context = await browser.newContext();
  try {
    const page = await context.newPage();
    /** @param {object} args @param {boolean} expose @param {boolean} [srcdoc] */
    const open = async (args, expose, srcdoc = false) => {
      await page.goto(host.open("items.get", args, expose, srcdoc));
      await page.waitForFunction(() => /** @type {any} */ (window).__host?.initialized, null, { timeout: 10000 }).catch(() => {});
      const view = page.frames().find((f) => f.url().startsWith(host.sandboxOrigin))?.childFrames()[0];
      if (!view) throw new Error(`${name}: no view frame`);
      await view.waitForSelector("h1");
      return view;
    };
    const state = () => page.evaluate(() => /** @type {any} */ (window).__host);
    // No natural case in the example: a link to a fragment of the view. The target is far down a
    // short box that scrolls (the host sizes the frame to the view, so the view itself does not),
    // and what the link did is read from the box and the frame's address.
    /** @param {import("@playwright/test").Frame} view */
    const followFragment = async (view) => {
      await view.evaluate(() => {
        const box = document.createElement("div");
        box.id = "smoke-box";
        // Through the CSSOM: the view's policy refuses a style attribute.
        box.style.height = "60px";
        box.style.overflow = "auto";
        const spacer = document.createElement("div");
        spacer.style.height = "2000px";
        const target = document.createElement("p");
        target.id = "smoke-target";
        // A skip link's target: it takes focus when the link is followed.
        target.tabIndex = -1;
        target.textContent = "Target";
        box.append(spacer, target);
        const link = document.createElement("a");
        link.setAttribute("href", "#smoke-target");
        link.id = "smoke-fragment";
        link.textContent = "Target";
        document.body.prepend(link, box);
      });
      await view.click("#smoke-fragment");
      await page.waitForTimeout(300);
      return view
        .evaluate(() => {
          const box = /** @type {HTMLElement} */ (document.getElementById("smoke-box"));
          const at = box.getBoundingClientRect();
          const target = /** @type {HTMLElement} */ (document.getElementById("smoke-target")).getBoundingClientRect();
          const inside = target.top >= at.top - 1 && target.bottom <= at.bottom + 1;
          const focused = document.activeElement?.id === "smoke-target";
          return { stayed: document.querySelector("h1") !== null, url: location.href, top: box.scrollTop, inside, focused };
        })
        .catch((/** @type {Error} */ e) => ({ stayed: false, url: view.url(), top: 0, inside: false, focused: false, error: e.message }));
    };
    /** @param {import("@playwright/test").Frame} view */
    const followEncodedFragments = async (view) => {
      const ordinary = await context.newPage();
      try {
        await ordinary.setContent("<!doctype html><body></body>");
        for (const fragment of ["a%20b", "caf%E9"]) {
          const expected = await ordinary.evaluate((current) => {
            document.body.replaceChildren();
            for (const id of ["a b", "a%20b", "caf\uFFFD"]) {
              const target = document.createElement("p");
              target.id = id;
              target.textContent = id;
              document.body.append(target);
            }
            const link = document.createElement("a");
            link.href = `#${current}`;
            link.textContent = "Target";
            document.body.prepend(link);
            link.click();
            return document.querySelector(":target")?.id ?? null;
          }, fragment);
          await view.locator(`a[href="#${fragment}"]`).click();
          await page.waitForTimeout(100);
          const found = await view.evaluate((id) => {
            const box = /** @type {HTMLElement} */ (document.getElementById("smoke-encoded-box"));
            const target = id ? document.getElementById(id) : null;
            const at = box.getBoundingClientRect();
            const targetBox = target?.getBoundingClientRect();
            return {
              expected: id,
              focused: document.activeElement?.id ?? null,
              inside: !!targetBox && targetBox.top >= at.top - 1 && targetBox.bottom <= at.bottom + 1,
            };
          }, expected);
          check(
            `${name}: ${fragment} follows the ordinary page's fragment target`,
            found.expected !== null && found.focused === found.expected && found.inside,
            JSON.stringify(found),
          );
        }

        await view.evaluate(() => {
          const box = /** @type {HTMLElement} */ (document.getElementById("smoke-encoded-box"));
          const add = (/** @type {string} */ tag, /** @type {Record<string, string>} */ attrs, into = box) => {
            const target = document.createElement(tag);
            for (const [key, value] of Object.entries(attrs)) target.setAttribute(key, value);
            into.append(target);
            return target;
          };
          add("a", { name: "n%20m", "data-smoke-target": "named-written", tabindex: "-1" }).textContent = "Named written";
          add("a", { name: "p q", "data-smoke-target": "named-decoded", tabindex: "-1" }).textContent = "Named decoded";
          add("a", { name: "same", "data-smoke-target": "name-shadow", tabindex: "-1" }).textContent = "Name shadow";
          add("p", { id: "same", "data-smoke-target": "id-wins", tabindex: "-1" }).textContent = "ID wins";
          const form = /** @type {HTMLFormElement} */ (add("form", { name: "f", id: "smoke-clobbered-form" }));
          const input = document.createElement("input");
          input.name = "localName";
          input.value = "a";
          form.append(input);
          add("a", { href: "#n%20m", id: "smoke-named-written-link" }, document.body).textContent = "Named written";
          add("a", { href: "#p%20q", id: "smoke-named-decoded-link" }, document.body).textContent = "Named decoded";
          add("a", { href: "#same", id: "smoke-id-wins-link" }, document.body).textContent = "ID wins";
          add("a", { href: "#f", id: "smoke-clobbered-form-link" }, document.body).textContent = "Clobbered form";
        });

        const cases = [
          { fragment: "n%20m", key: "named-written", ordinaryId: "n%20m", link: "#smoke-named-written-link" },
          { fragment: "p%20q", key: "named-decoded", ordinaryId: "p q", link: "#smoke-named-decoded-link" },
          { fragment: "same", key: "id-wins", ordinaryId: "same", link: "#smoke-id-wins-link" },
          { fragment: "f", key: null, ordinaryId: null, link: "#smoke-clobbered-form-link" },
        ];
        for (const current of cases) {
          const expected = await ordinary.evaluate(({ fragment, ordinaryId, key }) => {
            document.body.replaceChildren();
            if (ordinaryId !== null) {
              const target = document.createElement("p");
              target.id = ordinaryId;
              target.dataset.smokeTarget = key;
              document.body.append(target);
            } else {
              const form = document.createElement("form");
              form.name = "f";
              const input = document.createElement("input");
              input.name = "localName";
              input.value = "a";
              form.append(input);
              document.body.append(form);
            }
            const link = document.createElement("a");
            link.href = `#${fragment}`;
            document.body.prepend(link);
            link.click();
            return document.querySelector(":target")?.dataset.smokeTarget ?? null;
          }, current);
          await view.evaluate(() => {
            /** @type {HTMLElement} */ (document.getElementById("smoke-encoded-box")).scrollTop = 0;
          });
          await view.locator(current.link).click();
          await page.waitForTimeout(100);
          const found = await view.evaluate(({ key, expected }) => {
            const box = /** @type {HTMLElement} */ (document.getElementById("smoke-encoded-box"));
            const target = key ? document.querySelector(`[data-smoke-target="${key}"]`) : null;
            const at = box.getBoundingClientRect();
            const targetBox = target?.getBoundingClientRect();
            const focused = document.activeElement?.getAttribute("data-smoke-target") ?? null;
            return {
              expected,
              focused,
              inside: !!targetBox && targetBox.top >= at.top - 1 && targetBox.bottom <= at.bottom + 1,
              top: box.scrollTop,
              focusedForm: document.activeElement === document.getElementById("smoke-clobbered-form"),
              formLocalName: document.getElementById("smoke-clobbered-form")?.localName,
            };
          }, { ...current, expected });
          check(
            `${name}: ${current.fragment} follows the ordinary page's fragment target`,
            found.expected === current.key && found.focused === current.key && (current.key === null ? !found.inside && found.top === 0 && !found.focusedForm : found.inside && found.top > 0),
            JSON.stringify(found),
          );
          if (current.key === null) {
            check(`${name}: a form's localName clobber is not the string a`, found.formLocalName !== "a", String(found.formLocalName));
          }
        }
      } finally {
        await ordinary.close();
      }
    };

    // An item the app does not have: the tool's result is an error, which the view shows.
    let view = await open({ id: "item_none" }, false);
    const failed = await view
      .waitForFunction(() => document.querySelector("[role=status]")?.textContent || null, null, { timeout: 10000 })
      .then((h) => h.jsonValue(), () => "");
    check(`${name}: a result that is an error reaches shown's failed`, failed === "invalid arguments: no item item_none", String(failed));

    view = await open({ id: item.id }, true);
    await view.waitForFunction((title) => document.querySelector("h1")?.textContent === title, item.title, { timeout: 10000 });
    // A call whose result is an error rejects with what the tool said.
    await view.fill("input[type=email]", "nope");
    await view.fill("input[inputmode=decimal]", "1");
    await view.click("button");
    const refused = await view
      .waitForFunction(() => document.querySelector("[role=status]")?.textContent || null, null, { timeout: 10000 })
      .then((h) => h.jsonValue(), () => "");
    check(`${name}: call rejects with the text of a result that is an error`, refused === "invalid arguments: email: Enter a valid email address.", String(refused));
    const input = await view.evaluate(() => new Promise((told) => /** @type {any} */ (globalThis).__view.shown("items.get", { input: told })));
    check(`${name}: shown's input is the tool's arguments`, JSON.stringify(input) === JSON.stringify({ id: item.id }), JSON.stringify(input));

    await page.evaluate(() => /** @type {any} */ (window).__bridge.sendHostContextChange({ theme: "light" }));
    const theme = await view
      .waitForFunction(() => document.documentElement.dataset.theme === "light", null, { timeout: 5000 })
      .then(() => "light", () => view.evaluate(() => document.documentElement.dataset.theme));
    check(`${name}: a context the host changes after the handshake reaches context()`, theme === "light", String(theme));

    await view.evaluate(() => {
      const g = /** @type {any} */ (globalThis);
      g.__cancelled = new Promise((told) => g.__view.shown("items.get", { cancelled: told }));
    });
    await page.evaluate(() => /** @type {any} */ (window).__bridge.sendToolCancelled({ reason: "the user stopped it" }));
    const reason = await view.evaluate(() => Promise.race([/** @type {any} */ (globalThis).__cancelled, new Promise((r) => setTimeout(() => r("none"), 3000))]));
    check(`${name}: a cancelled tool call reaches shown's cancelled`, reason === "the user stopped it", String(reason));

    const aborted = await view.evaluate(async () => {
      const stop = new AbortController();
      const asked = /** @type {any} */ (globalThis).__view.call("items.get", { id: "hang" }, { signal: stop.signal }).then(() => "answered", (/** @type {Error} */ e) => e.message);
      await new Promise((r) => setTimeout(r, 200));
      stop.abort(new Error("stopped"));
      return asked;
    });
    await page.waitForFunction(() => /** @type {any} */ (window).__host.cancelled.length > 0, null, { timeout: 3000 }).catch(() => {});
    const cancelled = await state().then((s) => s.cancelled);
    check(`${name}: aborting a call rejects it and sends notifications/cancelled`, aborted === "stopped" && cancelled.length === 1, `${aborted}; ${JSON.stringify(cancelled)}`);

    const pinged = await page.evaluate(() => /** @type {any} */ (window).__bridge.request({ method: "ping" }).then(() => true, String));
    check(`${name}: the view answers the host's ping`, pinged === true, String(pinged));

    const origin = await view.evaluate(() => document.querySelector('meta[name="corten-origin"]')?.getAttribute("content"));
    await view.evaluate(() => /** @type {any} */ (globalThis).__view.openLink("/items/item_9"));
    const fragment = await followFragment(view);
    check(
      `${name}: a fragment link scrolls the view to its target and focuses it`,
      fragment.stayed && fragment.top > 0 && fragment.inside && fragment.focused && !fragment.url.includes("#"),
      JSON.stringify(fragment),
    );
    await view.evaluate(() => {
      const box = document.createElement("div");
      box.id = "smoke-encoded-box";
      box.style.height = "60px";
      box.style.overflow = "auto";
      const spacer = document.createElement("div");
      spacer.style.height = "2000px";
      for (const id of ["a b", "a%20b", "caf\uFFFD"]) {
        const target = document.createElement("p");
        target.id = id;
        target.tabIndex = -1;
        target.textContent = id;
        box.append(target);
      }
      const links = ["a%20b", "caf%E9"].map((fragment) => {
        const link = document.createElement("a");
        link.href = `#${fragment}`;
        link.textContent = fragment;
        return link;
      });
      document.body.prepend(...links, box);
      box.prepend(spacer);
    });
    await followEncodedFragments(view);
    // No natural case in the example: a form, and a dialog's.
    await view.evaluate(() => {
      const add = (/** @type {string} */ tag, /** @type {Record<string, string>} */ attrs, /** @type {Element} */ into = document.body) => {
        const element = document.createElement(tag);
        for (const [k, v] of Object.entries(attrs)) element.setAttribute(k, v);
        into.append(element);
        return element;
      };
      // Whether each submit was cancelled, read after corten/host's listener ran (it was added
      // first): the policy's form-action would stop a sent form too, so the frame staying proves
      // nothing alone.
      const g = /** @type {any} */ (globalThis);
      g.__submits = {};
      addEventListener("submit", (event) => (g.__submits[/** @type {Element} */ (event.target).id || "dialog"] = event.defaultPrevented));
      add("button", { id: "smoke-submit" }, add("form", { id: "smoke-form" })).textContent = "Send";
      const dialog = add("dialog", { id: "smoke-dialog" });
      add("button", { id: "smoke-close", value: "done" }, add("form", { method: "dialog" }, dialog)).textContent = "Close";
      /** @type {HTMLDialogElement} */ (dialog).show();
    });
    await view.click("#smoke-submit");
    await view.click("#smoke-close");
    await page.waitForTimeout(300);
    const links = await state().then((s) => s.links);
    check(
      `${name}: openLink reads a path against the app's origin, and a fragment link stays in the view`,
      links.join() === new URL("/items/item_9", origin ?? "").href,
      `${links.join()} (origin ${origin})`,
    );
    // No natural case in the example: the other links a view may have, an image map's area, SVG's
    // links, whose `href` comes before an `xlink:href`, and one in an open shadow tree. Each goes
    // where an `<a href>` does.
    await view.evaluate(() => {
      const [svgNs, xlink] = ["http://www.w3.org/2000/svg", "http://www.w3.org/1999/xlink"];
      const map = document.createElement("map");
      map.name = "smoke-map";
      const area = document.createElement("area");
      area.setAttribute("href", "/items/area");
      map.append(area);
      const image = document.createElement("img");
      image.id = "smoke-area";
      image.alt = "Map";
      image.useMap = "#smoke-map";
      image.width = image.height = 40;
      image.src = "data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==";
      area.shape = "default";
      const svg = document.createElementNS(svgNs, "svg");
      svg.setAttribute("width", "120");
      svg.setAttribute("height", "40");
      /** @type {[string, string | null, string | null][]} */
      const links = [["svg", "/items/svg", null], ["xlink", null, "/items/xlink"], ["both", "/items/both", "/items/not"], ["xlink-fragment", null, "#smoke-target"]];
      for (const [i, [id, href, old]] of links.entries()) {
        const link = document.createElementNS(svgNs, "a");
        if (href) link.setAttribute("href", href);
        if (old) link.setAttributeNS(xlink, "xlink:href", old);
        const shape = document.createElementNS(svgNs, "rect");
        shape.id = `smoke-${id}`;
        for (const [k, v] of Object.entries({ x: i * 30, y: 0, width: 25, height: 40 })) shape.setAttribute(k, String(v));
        link.append(shape);
        svg.append(link);
      }
      const shadowed = document.createElement("div");
      const within = document.createElement("a");
      within.setAttribute("href", "/items/shadow");
      const text = document.createElement("span");
      text.id = "smoke-shadow";
      text.textContent = "Shadow";
      within.append(text);
      shadowed.attachShadow({ mode: "open" }).append(within);
      document.body.prepend(map, image, svg, shadowed);
      /** @type {HTMLElement} */ (document.getElementById("smoke-box")).scrollTop = 0;
    });
    // The area takes the image's clicks, so Playwright would say it covers the image.
    await view.click("#smoke-area", { force: true });
    // A click the script does not take navigates the frame, and the next link is gone with the view.
    for (const id of ["svg", "xlink", "both", "shadow", "xlink-fragment"]) await view.click(`#smoke-${id}`, { timeout: 3000 }).catch(() => {});
    await page.waitForFunction(() => /** @type {any} */ (window).__host.links.length > 5, null, { timeout: 3000 }).catch(() => {});
    await page.waitForTimeout(300);
    const others = await state().then((s) => s.links.slice(1));
    const scrolled = await view
      .evaluate(() => /** @type {HTMLElement} */ (document.getElementById("smoke-box")).scrollTop > 0 && document.activeElement?.id === "smoke-target")
      .catch((/** @type {Error} */ e) => e.message);
    check(
      `${name}: an area's link, SVG's by href or xlink:href and one in a shadow tree go to the host, and an xlink:href fragment scrolls the view`,
      others.join() === ["area", "svg", "xlink", "both", "shadow"].map((path) => new URL(`/items/${path}`, origin ?? "").href).join() && scrolled === true,
      `${others.join()}; scrolled ${scrolled}; at ${view.url()}`,
    );
    const forms = await view.evaluate(() => {
      const dialog = /** @type {HTMLDialogElement} */ (document.getElementById("smoke-dialog"));
      const submits = /** @type {any} */ (globalThis).__submits;
      return { stayed: document.getElementById("smoke-form") !== null, open: dialog.open, value: dialog.returnValue, submits };
    });
    check(
      `${name}: a form's submit is cancelled and a dialog's closes its dialog`,
      forms.stayed && forms.submits["smoke-form"] === true && forms.submits.dialog === false && !forms.open && forms.value === "done",
      JSON.stringify(forms),
    );

    // A proxy that loads the view with `srcdoc` (the spec leaves how to the host): the document's
    // base is the proxy's, so a fragment the browser followed would navigate the frame to the
    // proxy's address, which the sandbox refuses.
    view = await open({ id: item.id }, false, true);
    const srcdoc = await followFragment(view);
    check(
      `${name}: in a view the proxy loads with srcdoc, a fragment link scrolls it and the frame keeps its document`,
      srcdoc.stayed && srcdoc.url === "about:srcdoc" && srcdoc.top > 0 && srcdoc.inside && srcdoc.focused,
      JSON.stringify(srcdoc),
    );
  } finally {
    await context.close();
  }

  // On a page another site frames, corten/host posts nothing to its parent and does nothing.
  const pageContext = await browser.newContext();
  try {
    const parent = await pageContext.newPage();
    await parent.goto(`${host.hostOrigin}/inert`);
    const framed = () => parent.frames().find((f) => f.url().startsWith(`${host.sandboxOrigin}/inert.html`));
    for (let tries = 0; !framed() && tries < 100; tries += 1) await parent.waitForTimeout(100);
    const frame = framed();
    if (!frame) throw new Error(`${name}: the framed page did not load`);
    const inert = await frame
      .waitForFunction(() => /** @type {any} */ (globalThis).__inert ?? null, null, { timeout: 10000 })
      .then((h) => h.jsonValue(), (e) => String(e));
    await parent.waitForTimeout(300);
    const posted = await parent.evaluate(() => /** @type {any} */ (globalThis).__posted);
    const said = "Error: corten: not in an MCP Apps host";
    check(
      `${name}: corten/host on an ordinary framed page posts nothing to its parent and does nothing`,
      posted.length === 0 && inert?.told?.length === 0 && inert?.refused?.join() === `${said},${said}`,
      `${JSON.stringify(inert)}; posted ${JSON.stringify(posted)}`,
    );
  } finally {
    await pageContext.close();
  }
}
