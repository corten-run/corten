import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import test from "node:test";
import { chromium } from "@playwright/test";
import { records } from "../marketplace/fixtures.mjs";
import { labels } from "../marketplace/records.mjs";
import { referenceHtml } from "../marketplace/reference.mjs";
import { runJourney, watchPage } from "./journey.mjs";
import { matrix, options, passed, result } from "./run.mjs";

const args = ["w1", "--build", "--out", "results"];
test("the remote command selects 240 distinct cases and only a complete pass qualifies", () => {
  const { apps, cases } = options(args);
  assert.equal(apps.length, 10);
  assert.equal(new Set(cases).size, 24);
  const cells = matrix(apps, cases);
  assert.ok(Object.values(cells).flat().every(row => row.outcome === "not-run" && !row.qualificationPassed));
  assert.equal(passed(cells), false);
  for (const app of apps) cells[app] = cells[app].map(row => result(row.case));
  assert.equal(passed(cells), true);
  cells.corten[0] = result(cases[0], "Missing item: expected HTTP 404");
  assert.equal(passed(cells), false);
  assert.equal(cells.corten[0].outcome, "failed");
  cells.corten = matrix(["astro"], cases).corten;
  assert.equal(cells.corten[0].outcome, "unsupported");
  assert.equal(passed(cells), false);
  assert.throws(() => options([...args, "--apps", "unknown"]));
  assert.throws(() => options([...args, "--cases", cases[0] + "," + cases[0]]));
});

const base = "http://local.test";
test("the expected missing document and rejected POST do not mask same-origin failures", () => {
  for (const event of ["pageerror", "requestfailed", "response"]) {
    const page = new EventEmitter(), monitor = watchPage(page, base, "/missing");
    const request = { url: () => base + "/missing", method: () => "GET", resourceType: () => "script", isNavigationRequest: () => false };
    const response = (status, changes) => ({ status: () => status, request: () => ({ ...request, ...changes }), url: request.url });
    page.emit("response", response(404, { isNavigationRequest: () => true }));
    const post = { ...request, method: () => "POST", url: () => base + "/alert" };
    monitor.beginForm(post.url(), true);
    page.emit("request", post);
    page.emit("response", { status: () => 422, request: () => post });
    page.emit("requestfailed", { url: () => "https://elsewhere.test/" });
    monitor.check();
    page.emit(event, event === "pageerror" ? Error("private") : event === "response" ? response(404) : request);
    assert.throws(monitor.check, /Page error: Error$|HTTP 404|Failed GET/);
  }
});

test("a JavaScript-disabled CSP script block is not a visible page failure", () => {
  const page = new EventEmitter(), monitor = watchPage(page, base, "/missing", false);
  const request = { url: () => base + "/assets/app.js", method: () => "GET", resourceType: () => "script",
    isNavigationRequest: () => false, failure: () => ({ errorText: "csp" }) };
  page.emit("requestfailed", request);
  monitor.check();
  page.emit("requestfailed", { ...request, failure: () => ({ errorText: "net::ERR_ABORTED" }) });
  assert.throws(monitor.check, /Failed GET script request/);
});

test("the missing-result check accepts a visible 404 with formatting whitespace", async t => {
  const browser = await chromium.launch({ executablePath: chromium.executablePath() });
  t.after(() => browser.close());
  await assert.doesNotReject(fixture(browser, { transform: html => html.replace("<h1>Not found</h1>", "<h1>404 </h1>") }));
  await assert.rejects(fixture(browser, { transform: html => html.replace("<h1>Not found</h1>", "<h1>404not found</h1>") }), /Missing item/);
});

test("a rejected alert does not excuse another unsuccessful POST", () => {
  for (const path of ["/other", "/alert"]) {
    const page = new EventEmitter(), monitor = watchPage(page, base, "/missing");
    monitor.beginForm(base + "/alert", true);
    for (const url of [base + "/alert", base + path]) {
      const post = { method: () => "POST", url: () => url, isNavigationRequest: () => false, resourceType: () => "fetch" };
      page.emit("request", post);
      page.emit("response", { status: () => 400, request: () => post });
    }
    assert.throws(monitor.check, /POST/);
  }
});

test("a journey starts only after both context and page creation succeed", async () => {
  const unavailable = async () => { throw Error("unavailable"); };
  let started = false;
  for (const newContext of [unavailable, async () => ({ setDefaultTimeout() {}, newPage: unavailable, close() {} })]) {
    await assert.rejects(runJourney({ newContext }, base, {}, {}, () => { started = true; }), /unavailable/);
    assert.equal(started, false);
  }
});

async function fixture(browser, { transform = html => html, js = false } = {}) {
  const catalog = records(), locale = "de-DE", text = labels[locale], posts = [];
  const serve = async route => {
    const request = route.request(), url = new URL(request.url()), record = catalog[url.pathname.split("/").pop()];
    const html = (body, status = 200) => route.fulfill({ status, contentType: "text/html; charset=utf-8", body: transform(body) });
    if (url.pathname === "/") return html("<h1>Popular items</h1>");
    if (!record) return html("<h1>Not found</h1>", 404);
    const query = Object.fromEntries(url.searchParams);
    if (request.method() === "POST" || query.email) {
      const data = request.method() === "POST" ? new URLSearchParams(request.postData()) : url.searchParams;
      const email = data.get("email"), price = data.get("target_price");
      if (request.method() === "POST") posts.push([email, price]);
      query.message = email === "invalid-email" ? text.invalid_email : price === "0" ? text.invalid_price
        : text.alert_set.replace("{email}", email).replace("{price}", "1,25 $").replace("{title}", record.title);
    }
    const body = referenceHtml(record, locale, { ...query, all: query.offers === "all" })
      .replace(/<base [^>]+>/, "").replace("<body>", '<body><header><a href="/">Home</a></header>');
    return html(body);
  };
  const key = "fixture-de-DE-mobile-" + (js ? "js" : "no-js");
  let started = false;
  await runJourney({ async newContext(options) {
    assert.equal(options.javaScriptEnabled, js);
    assert.deepEqual(options.viewport, { width: 390, height: 844 });
    const context = await browser.newContext(options);
    await context.route(base + "/**", serve);
    return context;
  } }, base, { key, locale, device: "mobile", js }, catalog, () => { started = true; });
  assert.equal(started, true);
  return posts;
}

test("Chromium follows plain links and forms, checking localized changes and the missing item", async t => {
  const browser = await chromium.launch({ executablePath: chromium.executablePath() });
  t.after(() => browser.close());
  const email = "browser-fixture-de-DE-mobile-no-js@example.test";
  assert.deepEqual(await fixture(browser), [[email, "1,25"], ["invalid-email", "1,25"], [email, "0"]]);
  assert.equal(browser.contexts().length, 0);
});

test("Chromium rejects misleading visible results", async t => {
  const browser = await chromium.launch({ executablePath: chromium.executablePath() });
  t.after(() => browser.close());
  await Promise.all([
    assert.rejects(fixture(browser, { transform: html => html.replace("<main>", '<main style="opacity:0">') }), /Open first item/),
    assert.rejects(fixture(browser, { transform: html => html.replace('class="marketplace__message"',
      'class="marketplace__message" style="height:0;overflow:hidden"') }), /Save alert/),
    assert.rejects(fixture(browser, { transform: html => html.replace('name="target_price"></label><button',
      'name="target_price"></label><button formmethod="get"') }), /Save alert: .*POST/),
    assert.rejects(fixture(browser, { js: true, transform: html => html.replace("<h1>Not found</h1>",
      `<body><script>setTimeout(() => document.body.innerHTML = '<h1>Not found</h1><article class="marketplace">Stale</article>', 500)</script>`) }), /Missing item/),
    assert.rejects(fixture(browser, { transform: html => html.replace("<h1>Popular items</h1>", '<main><a href="/wrong">Card Market</a></main>') }), /Follow Home/),
  ]);
});

test("Chromium rejects invisible prices and partially clipped tables", async t => {
  const browser = await chromium.launch({ executablePath: chromium.executablePath() });
  t.after(() => browser.close());
  const styled = css => fixture(browser, {
    transform: html => html.replace("</head>", `<style>${css}</style></head>`),
  });
  const short = (table, overflow) => `.marketplace__${table} tbody { display: block; height: 4em; overflow: ${overflow} }`;
  await Promise.all([
    styled(short("listings", "auto") + short("offers", "auto")),
    assert.rejects(styled(".marketplace__listings td:nth-child(5) { font-size: 0 }"), /Open first item/),
    assert.rejects(styled(".marketplace__listings td:nth-child(5) { transform: scaleX(0) }"), /Open first item/),
    assert.rejects(styled(".marketplace__offers td:nth-child(4) { transform: scaleX(0) }"), /Open first item/),
    assert.rejects(styled(short("listings", "hidden")), /Open first item/),
    assert.rejects(styled(short("offers", "clip")), /Open first item/),
  ]);
});

test("Chromium rejects clipped results and headings replaced after load", async t => {
  const browser = await chromium.launch({ executablePath: chromium.executablePath() });
  t.after(() => browser.close());
  const transient = heading => html => html.replace(heading, heading +
    `<script>window.onload = () => setTimeout(() => document.body.textContent = 'Gone', 250)</script>`);
  await Promise.all([
    assert.rejects(fixture(browser, { transform: html => html.replace("<main>", '<main style="height:0;overflow:hidden">') }), /Open first item/),
    assert.rejects(fixture(browser, { js: true, transform: transient("<h1>Not found</h1>") }), /Missing item/),
    assert.rejects(fixture(browser, { js: true, transform: transient("<h1>Popular items</h1>") }), /Follow Home/),
  ]);
});
