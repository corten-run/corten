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
    monitor.invalidForm(true);
    page.emit("response", response(422, { method: () => "POST" }));
    page.emit("requestfailed", { url: () => "https://elsewhere.test/" });
    monitor.check();
    page.emit(event, event === "pageerror" ? Error("private") : event === "response" ? response(404) : request);
    assert.throws(monitor.check, /Page error: Error$|HTTP 404|Failed GET/);
  }
});

test("Chromium follows plain links and forms, checking localized changes and the missing item", async t => {
  const browser = await chromium.launch({ executablePath: chromium.executablePath() });
  t.after(() => browser.close());
  const catalog = records(), locale = "de-DE", text = labels[locale], posts = [];
  const serve = async route => {
    const request = route.request(), url = new URL(request.url()), record = catalog[url.pathname.split("/").pop()];
    const html = (body, status = 200) => route.fulfill({ status, contentType: "text/html; charset=utf-8", body });
    if (url.pathname === "/") return html("<h1>Popular items</h1>");
    if (!record) return html("<h1>Not found</h1>", 404);
    const query = Object.fromEntries(url.searchParams);
    if (request.method() === "POST") {
      const data = new URLSearchParams(request.postData());
      const email = data.get("email"), price = data.get("target_price");
      posts.push([email, price]);
      query.message = email === "invalid-email" ? text.invalid_email : price === "0" ? text.invalid_price
        : text.alert_set.replace("{email}", email).replace("{price}", "1,25 $").replace("{title}", record.title);
    }
    const body = referenceHtml(record, locale, { ...query, all: query.offers === "all" })
      .replace(/<base [^>]+>/, "").replace("<body>", '<body><header><a href="/">Home</a></header>');
    return html(body);
  };
  const key = "fixture-de-DE-mobile-no-js";
  await runJourney({ async newContext(options) {
    assert.equal(options.javaScriptEnabled, false);
    assert.deepEqual(options.viewport, { width: 390, height: 844 });
    const context = await browser.newContext(options);
    await context.route(base + "/**", serve);
    return context;
  } }, base, { key, locale, device: "mobile", js: false }, catalog);
  assert.equal(browser.contexts().length, 0);
  const email = `browser-${key}@example.test`;
  assert.deepEqual(posts, [[email, "1,25"], ["invalid-email", "1,25"], [email, "0"]]);
});
