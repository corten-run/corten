import assert from "node:assert/strict";
import { EventEmitter, once } from "node:events";
import { createServer } from "node:http";
import test from "node:test";
import { chromium } from "@playwright/test";
import { steady } from "../../scripts/lib/steady.mjs";
import { records } from "./fixtures.mjs";
import { expectedArticle, expectedPageChecks, verifyDocumentHeaderChecks, verifyDocumentHeaders } from "./contract.mjs";
import { catalogServer } from "./upstream.mjs";
import { assetSteps, checkApp, compareStyle, intentionalDisabledPreload, isScriptPreload, referenceHtml, snapshotArticle, trackPageAssets } from "./check.mjs";

const documentHeaders = {
  "Content-Security-Policy": "style-src 'unsafe-inline'; SCRIPT-SRC 'self'; frame-ancestors 'none'",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Cross-Origin-Opener-Policy": "same-origin",
  "Permissions-Policy": "geolocation=()",
  "Cache-Control": "private, no-cache",
};
test("document floor evaluates effective header values and accepts alternate encodings", () => {
  const path = "/catalog/record_1";
  const verify = (changes = {}) => verifyDocumentHeaders({ path, status: 200,
    headers: Object.entries({ "Content-Type": "text/html; charset=utf-8", ...documentHeaders, ...changes })
      .flatMap(([name, values]) => [values].flat().filter((value) => value !== null).map((value) => ({ name: name.toLowerCase(), value })))
      .filter(({ name }) => name !== "content-security-policy-report-only") }, path);
  verify();
  verify({ "Content-Security-Policy": ["OBJECT-SRC 'none'", "DeFaUlT-SrC 'self'; SCRIPT-SRC 'nonce-example'"],
    "X-Frame-Options": " SameOrigin ", "X-Content-Type-Options": " NoSnIfF ",
    "Referrer-Policy": ["unsafe-url", "strict-origin, unknown-policy"], "Cache-Control": "no-store",
    "Cross-Origin-Opener-Policy": 'same-origin;report-to="diagnostics"' });
  verify({ "Content-Security-Policy": ["script-src 'self'; frame-ancestors *", "frame-ancestors 'self'"] });
  verify({ "Cross-Origin-Opener-Policy": 'same-origin;mode=strict; flag;note="semi;colon";report-to=?0' });
  verify({ "Cross-Origin-Opener-Policy": 'same-origin;bin=:YWJj:;count=3;ratio=1.25' });
  for (const [changes, error] of [
    [{ "Content-Security-Policy": "\u00a0script-src 'self'; frame-ancestors 'none'" }, /restrict inline/],
    [{ "Content-Security-Policy": "script-src 'self' \u00a0; frame-ancestors 'none'" }, /restrict inline/],
    [{ "Cross-Origin-Opener-Policy": "same-origin;mode=?" }, /Cross-Origin-Opener-Policy/],
    [{ "Cross-Origin-Opener-Policy": "same-origin;stamp=@1" }, /Cross-Origin-Opener-Policy/],
    [{ "Cross-Origin-Opener-Policy": 'same-origin;label=%"caf%c3%a9"' }, /Cross-Origin-Opener-Policy/],
    [{ "Cross-Origin-Opener-Policy": 'same-origin;label=%"%ff"' }, /Cross-Origin-Opener-Policy/],
    [{ "Cross-Origin-Opener-Policy": "same-origin;bin=:a:" }, /Cross-Origin-Opener-Policy/],
    [{ "Cross-Origin-Opener-Policy": "same-origin;mode=ok, unsafe-none" }, /Cross-Origin-Opener-Policy/],
    [{ "Content-Type": "application/json" }, /text\/html/],
    [{ "Content-Security-Policy": null, "Content-Security-Policy-Report-Only": documentHeaders["Content-Security-Policy"] }, /enforced Content-Security-Policy/],
    [{ "Content-Security-Policy": "object-src 'none'; frame-ancestors 'none'" }, /enforced Content-Security-Policy/],
    [{ "Content-Security-Policy": "script-src 'unsafe-inline'; SCRIPT-SRC 'none'" }, /restrict inline/],
    [{ "Content-Security-Policy": "script-src 'self'; script-src-elem 'unsafe-inline'" }, /restrict inline/],
    [{ "Content-Security-Policy": "default-src 'self'; script-src-attr 'unsafe-inline'" }, /restrict inline/],
    [{ "Content-Security-Policy": "script-src 'self'; frame-ancestors *", "X-Frame-Options": "DENY" }, /cross-origin framing/],
    [{ "Content-Security-Policy": "default-src 'self'", "X-Frame-Options": "ALLOW-FROM https://example.test" }, /cross-origin framing/],
    [{ "X-Content-Type-Options": "sniff, nosniff" }, /nosniff/],
    [{ "Referrer-Policy": "no-referrer, unsafe-url" }, /Referrer-Policy/],
    [{ "Cross-Origin-Opener-Policy": "same-origin-allow-popups" }, /Cross-Origin-Opener-Policy/],
    [{ "Cross-Origin-Opener-Policy": ["same-origin", "unsafe-none"] }, /Cross-Origin-Opener-Policy/],
    [{ "Permissions-Policy": " " }, /permissions-policy/],
    [{ "Cache-Control": null }, /cache-control/],
  ]) assert.throws(() => verify(changes), error);
});

test("only explicit script preloads blocked with JS disabled and no actual CSP are intentional", () => {
  const failure = { javaScriptEnabled: false, resourceType: "script", errorText: "csp", scriptPreload: true, hasCsp: false };
  for (const link of [{ rel: "modulepreload" }, { rel: "preload", as: "script" }, { rel: "PRELOAD", as: "SCRIPT" }]) {
    assert.equal(isScriptPreload(link), true);
    assert.equal(intentionalDisabledPreload({ ...failure, scriptPreload: isScriptPreload(link) }), true);
    assert.equal(intentionalDisabledPreload({ ...failure, scriptPreload: isScriptPreload(link), hasCsp: true }), false);
  }
  for (const link of [{ rel: "preload", as: "style" }, { rel: "preload", as: "font" }, { rel: "preload" }, { rel: "stylesheet", as: "script" }, { rel: "notmodulepreload" }, {}]) {
    assert.equal(isScriptPreload(link), false);
    assert.equal(intentionalDisabledPreload({ ...failure, scriptPreload: isScriptPreload(link) }), false);
  }
  for (const change of [{ javaScriptEnabled: true }, { resourceType: "stylesheet" }, { errorText: "net::ERR_FAILED" }, { scriptPreload: false }, { hasCsp: true }]) assert.equal(intentionalDisabledPreload({ ...failure, ...change }), false);
});

test("browser outline detects extra native markup, text, hidden rows, wrong scope, and escaping", { timeout: 60000 }, async () => {
  const browser = steady(await chromium.launch());
  const page = await browser.newPage();
  const record = records().record_1;
  try {
    await page.setContent(referenceHtml(record));
    assert.deepEqual(await page.evaluate(snapshotArticle), expectedArticle(record));
    for (const mutate of [
      () => document.querySelector("article").append(document.createElement("strong")),
      () => document.querySelector("article h1").textContent = "wrong",
      () => document.querySelector("tbody tr").hidden = true,
      () => document.querySelector("tbody th").scope = "col",
      () => document.querySelector("article ul").insertAdjacentHTML("beforeend", '<li><img src="x"></li>'),
      () => document.querySelector("input").disabled = true,
    ]) {
      await page.setContent(referenceHtml(record));
      await page.evaluate(mutate);
      await assert.rejects(async () => assert.deepEqual(await page.evaluate(snapshotArticle), expectedArticle(record)));
    }
    await page.setContent(referenceHtml(record));
    await page.evaluate(() => { globalThis.catalogInjected = true; });
    await assert.rejects(page.evaluate(snapshotArticle), /fixture HTML executed/);
    const shape = [{ tag: "article", box: [0, 0, 100, 20], style: { display: "block" } }];
    assert.doesNotThrow(() => compareStyle(shape, shape, "reference"));
    assert.throws(() => compareStyle([{ ...shape[0], box: [0, 0, 100, 30] }], shape, "reference"));
    assert.throws(() => compareStyle([{ ...shape[0], style: {} }], shape, "reference"));
  } finally { await browser.close(); }
});

test("a script still loading when the checker navigates retains its earlier request step", { timeout: 20000 }, async (t) => {
  const app = createServer((req, res) => {
    if (req.url === "/slow.js") return; // Hold the response until Chromium leaves this document.
    res.writeHead(200, { "Content-Type": "text/html" });
    res.end(req.url === "/first" ? '<script async src="/slow.js"></script>' : "next");
  });
  app.listen(0, "127.0.0.1");
  await once(app, "listening");
  t.after(() => { app.close(); app.closeAllConnections(); });
  const base = `http://127.0.0.1:${app.address().port}`;
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    const steps = await assetSteps(await page.context().newCDPSession(page), base);
    steps.begin("visit", "/first");
    await Promise.all([page.waitForRequest(base + "/slow.js", { timeout: 5000 }),
      page.goto(base + "/first", { waitUntil: "domcontentloaded" })]);
    steps.begin("related", "/second");
    const [detail] = await Promise.all([
      page.waitForEvent("requestfailed", { predicate: (r) => r.url() === base + "/slow.js", timeout: 5000 })
        .then((r) => [r.failure()?.errorText, steps.current]),
      page.goto(base + "/second"),
    ]);
    assert.deepEqual(detail, ["net::ERR_ABORTED", "related 2"]);
    assert.ok(steps.evidence().some((line) => [
      "/slow.js: request failed; document 1 (/first); requested during visit 1; reported during related 2",
      "/slow.js: no terminal event observed; document 1 (/first); requested during visit 1",
    ].includes(line)));
  } finally { await browser.close(); }
});

test("a dynamic import starting at load settles before the next visit", { timeout: 20000 }, async (t) => {
  const opened = Promise.withResolvers();
  const app = createServer((req, res) => {
    if (req.url === "/module.js") { res.writeHead(302, { Location: "/module-final.js" }).end(); return; }
    if (req.url === "/module-final.js") { opened.resolve(res); return; }
    res.writeHead(200, { "Content-Type": "text/html" });
    res.end(req.url === "/first" ? '<script>addEventListener("load", () => { import("/module.js"); });</script>' : "next");
  });
  app.listen(0, "127.0.0.1");
  await once(app, "listening");
  t.after(() => { app.close(); app.closeAllConnections(); });
  const base = `http://127.0.0.1:${app.address().port}`;
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    const failures = [];
    page.on("requestfailed", (request) => failures.push(request.failure()?.errorText));
    const settle = trackPageAssets(page);
    await Promise.all([page.waitForRequest(base + "/module-final.js", { timeout: 5000 }),
      page.goto(base + "/first", { waitUntil: "load", timeout: 5000 })]);
    const response = await opened.promise;
    let leaving = false;
    const next = settle().then(() => { leaving = true; return page.goto(base + "/second"); });
    await Promise.resolve();
    assert.equal(leaving, false, "load has fired but the module response is still held");
    response.writeHead(200, { "Content-Type": "text/javascript" }).end("export const ready = true;");
    const following = await next;
    assert.equal(following?.status(), 200);
    assert.deepEqual(failures, []);
  } finally { await browser.close(); }
});

test("the page asset wait refuses a stalled script or stylesheet, not ongoing data reads", async () => {
  const page = new EventEmitter();
  const settle = trackPageAssets(page, 5);
  const request = (type, from) => ({ resourceType: () => type, redirectedFrom: () => from });
  page.emit("request", request("fetch"));
  await settle();
  const script = request("script");
  const stylesheet = request("stylesheet");
  page.emit("request", script);
  page.emit("request", stylesheet);
  const waiting = settle();
  page.emit("requestfinished", request("stylesheet")); // A different request cannot settle the held stylesheet.
  page.emit("requestfailed", script);
  await assert.rejects(waiting, /did not settle within 5 ms \(1 pending\)/);
  const retry = settle();
  page.emit("requestfinished", stylesheet);
  await retry;
});

test("a completed redirect does not release the asset wait before the successor arrives", async () => {
  const page = new EventEmitter();
  const settle = trackPageAssets(page);
  const script = { resourceType: () => "script", redirectedFrom: () => null };
  const successor = { resourceType: () => "script", redirectedFrom: () => script };
  page.emit("request", script);
  let settled = false;
  const waiting = settle().then(() => { settled = true; });
  page.emit("response", { request: () => script, status: () => 302, headers: () => ({ location: "/next.js" }) });
  page.emit("requestfinished", script);
  await new Promise(setImmediate);
  assert.equal(settled, false);
  page.emit("request", successor);
  page.emit("requestfinished", successor);
  await waiting;
});

test("two failures at the same address and checker step retain distinct Chromium documents", { timeout: 20000 }, async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    const base = "http://catalog.test";
    const steps = await assetSteps(await page.context().newCDPSession(page), base);
    await page.route(base + "/same", (route) => route.fulfill({ contentType: "text/html", body: "<body></body>" }));
    await page.route(base + "/script.js", (route) => route.fulfill({ status: 503, body: "" }));
    const load = () => page.evaluate(() => new Promise((resolve) => {
      const script = document.createElement("script");
      script.onerror = () => resolve(true);
      script.src = "/script.js";
      document.body.append(script);
    }));
    steps.begin("visit", "/same");
    await page.goto(base + "/same");
    steps.begin("visit", "/same");
    await load(); // The outgoing document still exists during this checker step.
    await page.goto(base + "/same");
    await load();
    const rows = steps.evidence().filter((row) => row.startsWith("/script.js: HTTP 503"));
    assert.deepEqual(rows, [1, 2].map((n) =>
      `/script.js: HTTP 503; document ${n} (/same); requested during visit 2; reported during visit 2`));
  } finally { await browser.close(); }
});

test("a full buffer of disabled script preloads cannot hide a later stylesheet failure", async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ javaScriptEnabled: false });
    const base = "http://catalog.test";
    const steps = await assetSteps(await page.context().newCDPSession(page), base, false);
    const preloads = Array.from({ length: 20 }, (_, i) => `<link rel="modulepreload" href="/preload-${i}.js">`).join("");
    await page.route(base + "/preloads", (route) => route.fulfill({ contentType: "text/html", body: preloads }));
    await page.route(base + "/next", (route) => route.fulfill({ contentType: "text/html", body: '<link rel="stylesheet" href="/required.css">' }));
    await page.route(base + "/required.css", (route) => route.fulfill({ status: 503, contentType: "text/css", body: "" }));
    for (const path of ["/preloads", "/next"]) {
      steps.begin("visit", path);
      await page.goto(base + path);
    }
    const rows = steps.evidence();
    assert.equal(rows.length, 17, "sixteen observations and an omitted count");
    assert.ok(rows.includes("/required.css: HTTP 503; document 2 (/next); requested during visit 2; reported during visit 2"), rows.join("\n"));
    assert.match(rows.at(-1), /^[1-9]\d* further observations omitted$/);
  } finally { await browser.close(); }
});

test("pending requests do not crowd out the only confirmed script block", async () => {
  const session = new EventEmitter();
  session.send = async () => ({ frameTree: { frame: { id: "main" } } });
  const steps = await assetSteps(session, "http://catalog.test", false);
  const start = (id, type) => session.emit("Network.requestWillBeSent", {
    requestId: id, type, frameId: "main", loaderId: "one", request: { url: "http://catalog.test/" + id },
  });
  start("blocked.js", "Script");
  session.emit("Network.loadingFailed", { requestId: "blocked.js", blockedReason: "csp" });
  for (let i = 0; i < 20; i++) start(`pending-${i}.css`, "Stylesheet");
  const rows = steps.evidence();
  assert.ok(rows[0].startsWith("/blocked.js: request failed;"));
  assert.equal(rows.filter((line) => line.includes("no terminal event observed")).length, 15);
  assert.equal(rows.at(-1), "5 further observations omitted");
});

test("a redirected document keeps one generation and uses its destination address", async (t) => {
  const app = createServer((req, res) => {
    if (req.url === "/old") { res.writeHead(302, { location: "/actual" }); res.end(); return; }
    if (req.url === "/bad.js") { res.writeHead(503, { "Content-Type": "text/javascript" }); res.end(); return; }
    res.writeHead(200, { "Content-Type": "text/html" });
    res.end('<script src="/bad.js"></script>');
  });
  app.listen(0, "127.0.0.1");
  await once(app, "listening");
  t.after(() => { app.close(); app.closeAllConnections(); });
  const base = `http://127.0.0.1:${app.address().port}`;
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    const steps = await assetSteps(await page.context().newCDPSession(page), base);
    for (const path of ["/actual", "/old", "/actual"]) {
      steps.begin("visit", path);
      await page.goto(base + path);
    }
    assert.deepEqual(steps.evidence().filter((line) => line.startsWith("/bad.js: HTTP 503")), [1, 2, 3].map((n) =>
      `/bad.js: HTTP 503; document ${n} (/actual); requested during visit ${n}; reported during visit ${n}`));
  } finally { await browser.close(); }
});

test("complete check exercises both sources, no-JS/JS forms, independent styles, error propagation and single uncached reads", { timeout: 180000 }, async () => {
  const catalog = records();
  const upstream = catalogServer(catalog);
  upstream.listen(0, "127.0.0.1");
  await once(upstream, "listening");
  const upstreamBase = `http://127.0.0.1:${upstream.address().port}`;
  let source = "fixture";
  let broken = false;
  let scriptUnavailable = false;
  let brokenStyle = false;
  let omitPolicy = false;
  let revalidations = 0;
  const app = createServer(async (req, res) => {
    const url = new URL(req.url, "http://catalog");
    if (url.pathname === "/required.css") { res.writeHead(503, { "Content-Type": "text/css" }); res.end(); return; }
    if (url.pathname === "/required.js") {
      res.writeHead(scriptUnavailable ? 503 : 200, { "Content-Type": "text/javascript" });
      res.end(scriptUnavailable ? "unavailable" : "globalThis.requiredScript = true;");
      return;
    }
    const match = /^(\/api)?\/catalog\/(record_[1-9]\d*)$/.exec(url.pathname);
    if (!match) { res.writeHead(404); res.end("not found"); return; }
    const json = !!match[1];
    const id = match[2];
    let record = catalog[id];
    if (source === "api") {
      const response = await fetch(`${upstreamBase}/catalog/records/${id}`);
      if (!response.ok) { res.writeHead(response.status); res.end("upstream error"); return; }
      record = await response.json();
    }
    if (!record) { res.writeHead(404); res.end("not found"); return; }
    const tag = `"${id}-${encodeURIComponent(url.search)}"`;
    if (!json && req.headers["if-none-match"] === tag) {
      revalidations++;
      res.writeHead(304, { ...documentHeaders, ETag: tag }); res.end(); return;
    }
    res.writeHead(200, { "Content-Type": json ? "application/json" : "text/html", ...(json ? {} : { ETag: tag }),
      ...(json ? {} : omitPolicy ? { "Content-Security-Policy-Report-Only": documentHeaders["Content-Security-Policy"] } : documentHeaders),
      ...(brokenStyle && !json ? { "Content-Security-Policy": documentHeaders["Content-Security-Policy"].replace("style-src ", "style-src 'self' ") } : {}) });
    res.end(json ? JSON.stringify(broken ? { ...record, fields: [] } : record) :
      referenceHtml(record, url.searchParams.get("field") ?? "")
        .replace("</head>", (brokenStyle ? '<link rel="stylesheet" href="/required.css"><style>article { opacity: .5 }</style>' : "")
          + '<script defer src="/required.js"></script></head>'));
  });
  app.listen(0, "127.0.0.1");
  await once(app, "listening");
  const base = `http://127.0.0.1:${app.address().port}`;
  const browser = steady(await chromium.launch());
  try {
    const failingBrowser = { async newContext(options) {
      const context = await browser.newContext(options);
      const attach = context.newCDPSession.bind(context);
      context.newCDPSession = async (page) => {
        const session = await attach(page);
        const send = session.send.bind(session);
        session.send = (method, ...args) => method === "Page.getFrameTree" ? Promise.reject(new Error("fixture CDP setup refused")) : send(method, ...args);
        return session;
      };
      return context;
    } };
    await assert.rejects(checkApp({ base, catalog, source, upstream: upstreamBase, browser: failingBrowser }), /fixture CDP setup refused/);
    assert.equal(browser.contexts().length, 0, "a failed network observer setup must close its context");
    let checkedHeldAsset = false;
    const browserWithHeldAsset = { async newContext(options) {
      const context = await browser.newContext(options);
      if (!options.javaScriptEnabled || checkedHeldAsset) return context;
      const asset = `${base}/held.js`;
      const opened = Promise.withResolvers();
      await context.route(asset, opened.resolve);
      const newPage = context.newPage.bind(context);
      let isCheckedPage = true;
      context.newPage = async () => {
        const page = await newPage();
        if (!isCheckedPage) return page;
        isCheckedPage = false;
        const goto = page.goto.bind(page), evaluate = page.evaluate.bind(page);
        let visits = 0, finished = false;
        page.on("requestfinished", (request) => { if (request.url() === asset) finished = true; });
        page.goto = (...args) => {
          if (++visits === 2) {
            assert.ok(finished, "checker left the first document before its observed script finished");
            checkedHeldAsset = true;
          }
          return goto(...args);
        };
        page.evaluate = async (fn, ...args) => {
          const value = await evaluate(fn, ...args);
          if (fn === snapshotArticle && visits === 1) {
            const requested = page.waitForRequest(asset, { timeout: 5000 });
            await evaluate((url) => { void import(url); }, asset);
            await requested;
            const route = await opened.promise;
            // Give checkApp its next turn before releasing the held response.
            setImmediate(() => { route.fulfill({ contentType: "text/javascript", body: "export {};" }).catch(() => {}); });
          }
          return value;
        };
        return page;
      };
      return context;
    } };
    for (source of ["fixture", "api"]) {
      const result = await checkApp({ base, catalog, source, upstream: upstreamBase, browser: source === "fixture" ? browserWithHeldAsset : browser, app: "express" });
      assert.equal(result.jsonRecords, 500);
      assert.equal(result.profiles.length, 8);
      assert.equal(result.pages, expectedPageChecks(catalog));
      assert.equal(result.pages, 120);
      verifyDocumentHeaderChecks(result.documentHeaders, catalog, source);
      assert.equal(revalidations, 0, "document observations must be fresh HTTP representations, not cache revalidations");
      assert.equal(result.documentHeaders.length, 120 + (source === "api" ? 2 : 0));
      assert.ok(result.documentHeaders[0].headers.some(({ name, value }) => name === "content-security-policy" && value === documentHeaders["Content-Security-Policy"]));
      if (source === "api") assert.equal(result.upstream.readsPerRequest, 1);
    }
    assert.equal(checkedHeldAsset, true);
    source = "fixture";
    omitPolicy = true;
    await assert.rejects(checkApp({ base, catalog, source, upstream: upstreamBase, browser, app: "express" }), /enforced Content-Security-Policy/);
    const nonContender = await checkApp({ base, catalog, source, upstream: upstreamBase, browser, app: "nextjs" });
    assert.equal(Object.hasOwn(nonContender, "documentHeaders"), false);
    omitPolicy = false;
    scriptUnavailable = true;
    await assert.rejects(checkApp({ base, catalog, source, upstream: upstreamBase, browser }),
      (error) => /desktop-light js=true: browser\/resource errors/.test(error.message)
        && error.actual?.includes(`${base}/required.js: HTTP 503`)
        && error.message.includes("/required.js: HTTP 503; document 1 (/catalog/record_1); requested during visit 1; reported during visit 1"));
    scriptUnavailable = false;
    brokenStyle = true;
    await assert.rejects(checkApp({ base, catalog, source, upstream: upstreamBase, browser }),
      (error) => /Timeout|styles at/.test(error.message)
        && /desktop-light js=false asset observations:[\s\S]*\/required.css: HTTP 503; document 1/.test(error.message));
    brokenStyle = false;
    const newContext = browser.newContext.bind(browser);
    browser.newContext = async (options) => {
      const context = await newContext(options);
      await context.route(`${base}/required.js`, (route) => route.abort("aborted"));
      return context;
    };
    await assert.rejects(checkApp({ base, catalog, source, upstream: upstreamBase, browser }),
      (error) => /desktop-light js=true: browser\/resource errors/.test(error.message)
        && error.actual?.includes(`${base}/required.js: net::ERR_ABORTED (reported during visit 1)`)
        && error.message.includes("/required.js: request failed; document 1 (/catalog/record_1); requested during visit 1; reported during visit 1"));
    broken = true;
    await assert.rejects(checkApp({ base, catalog, source: "fixture", upstream: upstreamBase, browser }), /fixture mismatch/);
  } finally {
    await browser.close();
    app.close(); app.closeAllConnections();
    upstream.close(); upstream.closeAllConnections();
    await Promise.all([once(app, "close"), once(upstream, "close")]);
  }
});
