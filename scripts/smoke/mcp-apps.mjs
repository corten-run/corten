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
  const sandbox = createServer((req, res) => {
    if (req.url === "/sandbox.html") {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8", "content-security-policy": SPEC_DEFAULT_CSP });
      res.end('<!doctype html><html><head><style>html,body{margin:0;height:100%}</style></head><body><script src="/sandbox.js"></script></body></html>');
    } else if (req.url === "/sandbox.js") {
      res.writeHead(200, { "content-type": "text/javascript" });
      res.end(sandboxJs);
    } else {
      res.writeHead(404).end();
    }
  });
  const host = createServer(async (req, res) => {
    const path = new URL(req.url ?? "/", "http://host").pathname;
    if (path === "/") {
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
  const [hostOrigin, sandboxOrigin] = await Promise.all([listen(host), listen(sandbox)]);
  return {
    hostOrigin,
    sandboxOrigin,
    /** @param {string} tool @param {object} args */
    open: (tool, args) =>
      `${hostOrigin}/?${new URLSearchParams({ tool, arguments: JSON.stringify(args), sandbox: `${sandboxOrigin}/sandbox.html` })}`,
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
    }));
    check(`${name}: the view draws the tool's result, in the host's theme`, drawn && shown.theme === "dark", JSON.stringify(shown));

    // The frame is as tall as the view says: the host drew it 40px tall, and the view's first
    // size may already have its rows, so how many sizes it sent is not checked.
    await page.waitForFunction(() => {
      const host = /** @type {any} */ (window).__host;
      const frame = document.querySelector("iframe");
      return host.heights.length > 0 && frame?.clientHeight === host.heights.at(-1);
    }, null, { timeout: 5000 }).catch(() => {});
    const heights = await state().then((s) => s.heights);
    const frameHeight = await page.evaluate(() => document.querySelector("iframe")?.clientHeight);
    const viewHeight = await view.evaluate(() => Math.ceil(document.documentElement.getBoundingClientRect().height));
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
