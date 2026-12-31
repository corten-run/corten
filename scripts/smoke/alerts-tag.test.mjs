// Focused browser controls for the alerts smoke. No running watchlist needed.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import test from "node:test";
import { chromium, firefox } from "@playwright/test";
import { retrying } from "../lib/steady.mjs";
import { alertsReadFixture, askingInPlace, captureAlertsDraw, newsLeaveRead, pageRefresh, wholeAlertsNavigation } from "./page-refresh.mjs";
import { base, steps, within, withPage } from "./helpers.mjs";

for (const [name, wrong] of [
  ["an explicit retried alerts load stays pending without counting either document", ""],
  ["a runtime nav read during the recovered alerts load still counts", "nav"],
  ["a real document reload with the explicit Referer during alerts setup still counts", "reload"],
]) test(name, { timeout: 30_000 }, async (t) => {
  const reload = wrong === "reload";
  const browser = await (reload ? firefox : chromium).launch();
  t.after(() => browser.close());
  const runtime = readFileSync(new URL("../../crates/corten/js/dist/corten.js", import.meta.url));
  const runtimeRead = Promise.withResolvers();
  let fixtureReads = 0;
  const server = createServer((req, res) => {
    if (req.url === "/corten.js") return res.writeHead(200, { "content-type": "text/javascript" }).end(runtime);
    if (req.headers.corten === "nav") {
      runtimeRead.resolve();
      return; // Keep the read pending until the page closes, so no later draw changes the evidence.
    }
    const fixture = req.url.startsWith("/smoke/alerts/saving?");
    if (fixture) ++fixtureReads;
    else if (reload && req.url.startsWith("/alerts?")) runtimeRead.resolve();
    res.setHeader("content-type", "text/html");
    const head = wrong ? '<noscript data-corten-read-again="0.1"></noscript><script type="module" src="/corten.js"></script>' : "";
    res.end(fixture ? `<!doctype html><head>${head}</head><main><p>Saving...</p></main>` : "<p>Saved.</p>");
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  t.after(() => new Promise((done) => server.close(done)));
  const url = `http://127.0.0.1:${server.address().port}/alerts?saved=1`;
  const page = await browser.newPage();
  if (reload) await page.addInitScript(() => Object.defineProperty(window, "navigation", { value: undefined }));
  else retrying(page, "net::ERR_CONNECTION_REFUSED");
  const fixture = alertsReadFixture(url);
  page.on("request", fixture.onPart);
  await page.route(url, fixture.saving);
  if (!reload) await page.route(url, (route) => {
    // Refuse the browser response only after the pending fixture was selected.
    t.mock.method(route, "fulfill", () => route.abort("connectionrefused"));
    return route.fallback();
  }, { times: 1 });
  try {
    await fixture.goto({ goto: async (...args) => {
      const response = await page.goto(...args);
      // Model a delayed goto acknowledgement: the runtime's own read has started before
      // the test receives its response or opens either part gate.
      if (wrong) await within(5000, "runtime did not read the page", runtimeRead.promise);
      return response;
    } });
    if (reload) await page.waitForFunction(() => document.querySelector("p")?.textContent === "Saved.", null, { timeout: 5000 });
    assert.equal(await page.locator("p").textContent(), reload ? "Saved." : "Saving...");
    assert.equal(fixtureReads, reload ? 1 : 2);
    assert.deepEqual([...fixture.whole].map((r) => r.isNavigationRequest() ? "reload" : r.headers().corten), wrong ? [wrong] : []);
    if (reload) assert.equal([...fixture.whole][0].headers().referer, url.replace("/alerts?", "/smoke/alerts/saving?"));
  } finally {
    page.off("request", fixture.onPart);
    await fixture.close(page);
    await page.close();
  }
});

test("both alerts parts must read this receipt; a reload without it is still a page read", { timeout: 30_000 }, async (t) => {
  const browser = await firefox.launch();
  t.after(() => browser.close());
  const url = "http://localhost/alerts?saved=1", other = "http://localhost/alerts?saved=2";
  for (const [name, reads] of [
    ["receipt-less reload", [url, url]],
    ["changed first receipt", [other, url]],
    ["changed second receipt", [url, other]],
  ]) await t.test(name, async () => {
    const page = await browser.newPage();
    try {
      await page.route("**/*", (r) => r.fulfill({ contentType: "text/html", body: "<main></main>" }));
      await page.goto(url);
      const fixture = alertsReadFixture(url);
      page.on("request", fixture.onPart);
      for (const target of reads) await page.evaluate((target) => fetch(target, { headers: { corten: "action" } }).then(r => r.text()), target);
      assert.deepEqual(fixture.parts, reads);
      if (name !== "receipt-less reload") return assert.equal(fixture.stopped(), false);
      await page.evaluate(async () => {
        await fetch("/other/alerts?saved=1");
        await fetch("http://127.0.0.1/alerts?saved=1", { mode: "no-cors" });
        await fetch("/alerts?saved=1", { method: "POST" });
      });
      assert.equal(fixture.stopped(), true);
      await page.evaluate(() => history.replaceState(null, "", "/alerts"));
      await page.reload();
      assert.equal(fixture.stopped(), false);
      assert.deepEqual([...fixture.whole].map(r => r.url()), ["http://localhost/alerts"]);
    } finally {
      await page.close();
    }
  });
});

test("an extra part read during unroute counts even though the alerts fixture aborts it", { timeout: 30_000 }, async (t) => {
  const browser = await firefox.launch();
  t.after(() => browser.close());
  const server = createServer((req, res) => {
    const saving = req.url.startsWith("/smoke/alerts/saving?");
    if (req.headers.corten === "action") return res.end(saving ? "Saving..." : "Saved.");
    res.writeHead(200, { "content-type": "text/html" }).end("<p>Saving...</p>");
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  t.after(() => new Promise((done) => server.close(done)));
  const url = `http://127.0.0.1:${server.address().port}/alerts?saved=1`;
  const page = await browser.newPage();
  const fixture = alertsReadFixture(url);
  page.on("request", fixture.onPart);
  await page.route(url, fixture.saving);
  const read = () => page.evaluate(async () => {
    const response = await fetch(location.href, { headers: { corten: "action" } });
    return document.querySelector("p").textContent = await response.text();
  });
  await fixture.goto(page);
  fixture.first.resolve();
  assert.equal(await read(), "Saving...");
  fixture.next.resolve();
  assert.equal(await read(), "Saved.");
  assert.equal(fixture.stopped(), true);
  await fixture.close({ unroute: async (...args) => {
    await assert.rejects(read(), /NetworkError/);
    return page.unroute(...args);
  } });
  assert.equal(await page.locator("p").textContent(), "Saved.");
  assert.equal(fixture.parts.length, 3);
  assert.equal(fixture.stopped(), false);
});

test("a body failure aborts and drains an actual held Firefox alerts read without starting its fixture", { timeout: 30_000 }, async (t) => {
  const browser = await firefox.launch();
  t.after(() => browser.close());
  const page = await browser.newPage();
  await page.route(`${base}/start`, (route) => route.fulfill({ contentType: "text/html", body: "<main></main>" }));
  await page.goto(`${base}/start`);
  const reset = createServer((req) => req.socket.destroy());
  await new Promise((ready) => reset.listen(0, "127.0.0.1", ready));
  t.after(() => new Promise((done) => reset.close(done)));
  const held = Promise.withResolvers();
  const primary = new Error("body failed with the first part held");
  const secondary = new Error("abort acknowledgement lost");
  const logged = t.mock.method(console, "error", () => {});
  let fetches = 0, aborts = 0, settled = false, escaped;
  const failingPage = {
    evaluate: async () => "/alerts?saved=1", on: page.on.bind(page), off: page.off.bind(page),
    route: (url, handler) => page.route(url, async (route) => {
      const fetch = route.fetch.bind(route);
      t.mock.method(route, "fetch", () => {
        ++fetches;
        return fetch({ url: `http://127.0.0.1:${reset.address().port}/reset`, timeout: 2000 });
      });
      const abort = route.abort.bind(route);
      t.mock.method(route, "abort", async () => {
        ++aborts;
        await abort();
        throw secondary;
      });
      const work = handler(route);
      held.resolve();
      try { await work; } catch (error) { escaped = error; } finally { settled = true; }
    }),
    unroute: (url) => page.unroute(url),
    goto: async (url) => {
      await page.evaluate((url) => {
        window.heldRead = fetch(url, { headers: { corten: "action" } }).then(() => false, () => true);
      }, url);
      await within(3000, "first Firefox read did not enter its handler", held.promise);
      throw primary;
    },
  };
  await assert.rejects(pageRefresh(failingPage, false, false, [], false), (error) => error === primary);
  assert.equal(fetches, 0, "teardown must not start a fixture fetch");
  assert.equal(aborts, 1);
  assert.ok(logged.mock.calls.some(({ arguments: args }) => args.includes(secondary)));
  assert.equal(settled, true, "case returned before its held callback settled");
  assert.equal(escaped, undefined);
  assert.equal(await within(3000, "browser request still held", page.evaluate(() => window.heldRead)), true);
});

test("an in-flight fixture failure fails clean teardown, not Playwright's detached callback", async () => {
  const url = `${base}/alerts?saved=1`;
  const fixture = alertsReadFixture(url);
  const reset = new Error("ECONNRESET during fixture fetch");
  const response = Promise.withResolvers();
  const fetching = Promise.withResolvers();
  let aborts = 0;
  const work = fixture.saving({
    request: () => ({ method: () => "GET", headers: () => ({ corten: "action" }) }),
    fetch: () => { fetching.resolve(); return response.promise; }, abort: async () => { ++aborts; },
  });
  fixture.first.resolve();
  await fetching.promise;
  const closing = fixture.close({ unroute: async () => {} });
  // Reset only after unroute and entry into the drain; do not rely on a pre-existing error.
  await new Promise((done) => setImmediate(done));
  response.reject(reset);
  await assert.rejects(closing, (error) => error === reset);
  await work;
  assert.equal(aborts, 1);
});

test("a stalled fixture has a bounded drain and a late rejection remains handled", { timeout: 10_000 }, async () => {
  const fixture = alertsReadFixture(`${base}/alerts?saved=1`);
  const response = Promise.withResolvers();
  let aborted = false;
  const work = fixture.saving({
    request: () => ({ method: () => "GET", headers: () => ({ corten: "action" }) }),
    fetch: () => response.promise, abort: async () => { aborted = true; },
  });
  fixture.first.resolve();
  await new Promise((done) => setImmediate(done));
  await assert.rejects(fixture.close({ unroute: async () => {} }), /drain the alerts route callbacks/);
  response.reject(new Error("socket closed after the case ended"));
  await work;
  assert.equal(aborted, true);
});

test("a cleanup failure does not replace the original alerts failure", async (t) => {
  const first = new Error("navigation failed");
  const cleanup = new Error("unroute failed");
  const logged = t.mock.method(console, "error", () => {});
  const page = {
    evaluate: async () => "/alerts?saved=1", on() {}, off() {}, route() {},
    goto: async () => { throw first; }, unroute: async () => { throw cleanup; },
  };
  await assert.rejects(pageRefresh(page, false, false, [], false), (error) => error === first);
  assert.ok(logged.mock.calls.some(({ arguments: args }) => args.includes(cleanup)));
});

test("a late alerts visit is seeded once and its real reread must stay in the document", { timeout: 50_000 }, async (t) => {
  const browser = await firefox.launch();
  t.after(() => browser.close());
  const runtime = readFileSync(new URL("../../crates/corten/js/dist/corten.js", import.meta.url));
  for (const mode of ["delayed", "no reread", "no Saved draw", "document fallback", "driver refusal", "draw driver refusal", "teardown refusal"]) await t.test(mode, async (t) => {
    const hits = [];
    let wrote = 0;
    const server = createServer((req, res) => {
      if (req.url === "/corten.js") return res.writeHead(200, { "content-type": "text/javascript" }).end(runtime);
      res.setHeader("content-type", "text/html");
      if (req.url === "/start") return res.end('<!doctype html><head><script type="module" src="/corten.js"></script></head><main>Start</main>');
      const saving = req.url === "/smoke/alerts/saving?saved=1";
      if (!saving && req.url !== "/alerts?saved=1") return res.writeHead(404).end();
      const kind = saving ? "seed" : req.headers.purpose === "prefetch" ? "prefetch" : req.headers.corten ?? "document";
      hits.push({ kind, ms: performance.now() - wrote });
      const status = saving || performance.now() - wrote < 1500 ? "Saving..." : mode === "no Saved draw" ? "Still saving." : "Saved.";
      const tag = saving && mode !== "no reread" && mode !== "driver refusal" ? '<noscript data-corten-read-again="1" data-corten-head></noscript>' : "";
      const main = `<p id="alert-status">${status}</p>`;
      if (req.headers.corten === "nav") {
        if (saving || mode !== "document fallback") res.setHeader("corten-page", "1");
        return res.end(`${tag}${main}`);
      }
      res.end(`<!doctype html><main>${main}</main>`);
    });
    await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
    let page;
    try {
      page = await browser.newPage();
      const origin = `http://127.0.0.1:${server.address().port}`;
      const url = `${origin}/alerts?saved=1`;
      await page.goto(`${origin}/start`);
      if (mode === "delayed") await page.evaluate((target) => {
        const fetchPage = window.fetch;
        let first = true;
        window.fetch = async (input, init) => {
          if (first && String(input) === target && new Headers(init?.headers).get("corten") === "nav") {
            first = false;
            const prefetch = await fetchPage(input, { headers: { corten: "nav", purpose: "prefetch" } });
            await prefetch.text();
            await new Promise(resolve => setTimeout(resolve, 2500));
          }
          return fetchPage(input, init);
        };
      }, url);
      wrote = performance.now() - (mode === "delayed" ? 0 : 1500);
      const listeners = page.listenerCount("response");
      const unroute = page.unroute.bind(page);
      const refusal = new Error(mode);
      const removed = t.mock.method(page, "unroute", async (...args) => {
        await unroute(...args);
        if (mode === "teardown refusal") throw refusal;
      });
      if (mode === "driver refusal") {
        const evaluate = page.evaluate.bind(page);
        t.mock.method(page, "evaluate", (fn, ...args) => args.length ? evaluate(fn, ...args) : Promise.reject(refusal));
      }
      if (mode === "draw driver refusal") t.mock.method(page, "waitForFunction", async () => { throw refusal; });
      if (mode.endsWith("refusal")) {
        await assert.rejects(wholeAlertsNavigation(page, url), error => error === refusal);
        assert.equal(removed.mock.calls.length, 1);
        assert.equal(page.listenerCount("response"), listeners);
        return;
      }
      const { initial, final, read, drawn } = await wholeAlertsNavigation(page, url);
      assert.equal(page.listenerCount("response"), listeners);
      assert.equal(removed.mock.calls.length, 1);
      assert.equal(removed.mock.calls[0].arguments[0], url);
      assert.equal(initial.status, "Saving...");
      if (mode === "no reread" || mode === "no Saved draw") {
        const reread = mode === "no Saved draw";
        assert.equal(read, reread);
        assert.equal(drawn, false);
        assert.equal(final.status, reread ? "Still saving." : "Saving...");
        assert.deepEqual(hits.map(hit => hit.kind), reread ? ["seed", "nav"] : ["seed"]);
        await page.goto(`${origin}/start`);
        assert.equal(await page.locator("main").textContent(), "Start");
        return;
      }
      assert.equal(read, true);
      assert.equal(drawn, true);
      assert.equal(final.status, "Saved.");
      assert.equal(final.at, url);
      assert.deepEqual(hits.map(hit => hit.kind), mode === "delayed" ? ["prefetch", "seed", "nav"] : ["seed", "nav", "document"]);
      assert.equal(final.sameDocument, mode === "delayed");
      if (mode === "delayed") {
        assert.ok(hits[1].ms > 1500, "navigation must reach the renderer after the write lag");
        assert.ok(initial.key);
        assert.equal(final.key, initial.key);
        assert.equal(final.entries, initial.before + 1);
      }
    } finally {
      try { await page?.close(); } finally { await new Promise((closed) => server.close(closed)); }
    }
  });
});

test("News leave proves the armed timer, exact visit and press cutoff", { timeout: 60_000 }, async (t) => {
  const runtime = readFileSync(new URL("../../crates/corten/js/dist/corten.js", import.meta.url));
  const receipt = "/alerts?saved=1";
  for (const engine of [chromium, firefox]) await t.test(engine.name(), async (t) => {
    const browser = await engine.launch({ timeout: 5000 });
    try {
      for (const mode of ["stay", "leave", "read before News draws", "read when the timer is due", "zero interval", "late draw"]) await t.test(mode, async () => {
        const hits = [];
        const competitors = { page: Promise.withResolvers(), action: Promise.withResolvers() };
        const afterPress = Promise.withResolvers();
        const late = Promise.withResolvers();
        const server = createServer(async (req, res) => {
          if (req.url === "/corten.js") return res.writeHead(200, { "content-type": "text/javascript" }).end(runtime);
          res.setHeader("content-type", "text/html");
          if (req.url === "/start") return res.end(
            '<!doctype html><head><title>Start</title><script type="module" src="/corten.js"></script></head><header><a href="/news">News</a></header><main>Start</main>',
          );
          hits.push({ at: req.url, kind: req.headers.corten, note: req.headers["smoke-note"] });
          res.setHeader("corten-page", "1");
          if (req.url === "/news") {
            // The independent GET (or the deliberate regression) starts while News is pending.
            await afterPress.promise;
            return res.end("<title>News | Watchlist</title><main>News</main>");
          }
          if (req.url === "/alerts?independent=1" || req.url === "/alerts?regression=1") afterPress.resolve();
          const kind = req.headers.corten;
          if (req.url === receipt && (kind === "page" || kind === "action")) competitors[kind].resolve();
          if (req.url !== "/smoke/alerts/saving?saved=1") return res.end('<main><p id="alert-status">Saved.</p></main>');
          await Promise.all(Object.values(competitors).map(({ promise }) => promise));
          if (mode === "late draw") await late.promise;
          const seconds = mode === "zero interval" ? 0 : 1;
          res.end(`<title>Alerts | Watchlist</title><noscript data-corten-read-again="${seconds}" data-corten-head></noscript>
            <main><p id="alert-status">Saving...</p><template data-corten-read-again="1" data-from="/alerts?saved=1"></template></main>`);
        });
        let owned;
        try {
          await within(5000, "listen for the News leave fixture", new Promise((ready, reject) => {
            server.once("error", reject);
            server.listen(0, "127.0.0.1", ready);
          }));
          const origin = `http://127.0.0.1:${server.address().port}`;
          await withPage(browser, "News leave browser control", async (page) => {
            owned = page;
            await within(5000, "prepare the competing reads", page.addInitScript(({ receipt, mode }) => {
              navigation.addEventListener("navigate", (event) => {
                const { pathname, search } = new URL(event.destination.url);
                if (pathname + search === receipt && event.navigationType === "push") {
                  // Same receipt, earlier request, same runtime header family, but not this visit.
                  void fetch(receipt, { headers: { corten: "page" } }).catch(() => {});
                  void fetch(receipt, { headers: { corten: "action" } }).catch(() => {});
                }
                if (pathname === "/news") {
                  if (mode === "read when the timer is due") setTimeout(() => {
                    if (document.querySelector("#alert-status[data-smoke-news-leave]"))
                      void fetch("/alerts?regression=1", { headers: { corten: "nav" }, signal: event.signal }).catch(() => {});
                  }, 1000);
                  // Run in the next task, after all navigate listeners saw the signal. A
                  // microtask can run between listeners. The server still holds News.
                  const { port1, port2 } = new MessageChannel();
                  port1.onmessage = () => {
                    port1.close();
                    port2.close();
                    const read = mode === "read before News draws"
                      ? fetch("/alerts?regression=1", { headers: { corten: "nav" }, signal: event.signal })
                      : fetch("/alerts?independent=1");
                    void read.catch(() => {});
                  };
                  port2.postMessage(null);
                }
              });
            }, { receipt, mode }));
            await within(5000, "load the News leave fixture", page.goto(`${origin}/start`));
            const run = newsLeaveRead(page, origin + receipt, mode !== "stay");
            if (mode === "read before News draws" || mode === "read when the timer is due") {
              await assert.rejects(run, /an alerts read started after pressing News \(title: Alerts \| Watchlist\)/);
            } else if (mode === "zero interval") {
              await assert.rejects(run, /seeded alerts draw was not armed/);
            } else if (mode === "late draw") {
              await assert.rejects(run, /draw and qualify the alerts visit did not settle in 5 s/);
            } else if (mode === "stay") {
              assert.deepEqual(await run, { url: origin + receipt, pressed: false, title: "Alerts | Watchlist", type: "replace", answered: true });
              await steps(5000, "the real timer read did not draw Saved.").poll(() =>
                page.evaluate(() => document.getElementById("alert-status")?.textContent === "Saved."));
            } else await run;
          }, 5000);
          assert.equal(owned.isClosed(), true);
          assert.equal(hits.filter(({ at }) => at.startsWith("/smoke/alerts/saving?")).length, 1);
          assert.ok(hits.some(({ at, kind }) => at === receipt && kind === "page"));
          assert.ok(hits.some(({ at, kind }) => at === receipt && kind === "action"));
          assert.ok(hits.every(({ note }) => note === undefined), "no smoke header may reach the server");
          assert.equal(hits.filter(({ at, kind }) => at === receipt && kind === "nav").length, mode === "stay" ? 1 : 0);
          if (mode === "leave") assert.ok(hits.some(({ at }) => at === "/alerts?independent=1"));
          if (mode === "zero interval" || mode === "late draw") assert.ok(!hits.some(({ at }) => at === "/news"));
        } finally {
          afterPress.resolve();
          late.resolve();
          for (const gate of Object.values(competitors)) gate.resolve();
          await within(5000, "close the News leave fixture server", new Promise((done) => {
            server.close(done);
            server.closeAllConnections();
          }));
        }
      });
    } finally {
      await within(5000, "close the News leave fixture browser", browser.close());
    }
  });
});

test("a refused alerts precommit rejects finished without an unhandled committed rejection", { timeout: 30_000 }, async (t) => {
  for (const engine of [chromium, firefox]) await t.test(engine.name(), async () => {
    const browser = await engine.launch();
    try {
      const page = await browser.newPage();
      await page.route("http://localhost/**", (route) => route.fulfill({ contentType: "text/html", body: "<main>Start</main>" }));
      await page.goto("http://localhost/start");
      await page.evaluate(() => {
        navigation.addEventListener("navigate", event => event.preventDefault(), { once: true });
        window.rejections = [];
        window.addEventListener("unhandledrejection", event => {
          event.preventDefault();
          window.rejections.push(event.reason?.name);
        });
      });
      await assert.rejects(wholeAlertsNavigation(page, "http://localhost/alerts?saved=1"), /AbortError|The operation was aborted/);
      // Deliver a deliberate test rejection as a checkpoint after both navigation promises settled.
      assert.deepEqual(await within(3000, "missing rejection checkpoint", page.evaluate(() => new Promise((resolve) => {
        const checkpoint = new Error("checkpoint");
        window.addEventListener("unhandledrejection", function done(event) {
          if (event.reason !== checkpoint) return;
          window.removeEventListener("unhandledrejection", done);
          resolve(window.rejections);
        });
        Promise.reject(checkpoint);
      }))), ["Error"]);
      assert.equal(await page.locator("main").textContent(), "Start");
    } finally {
      await browser.close();
    }
  });
});

test("only the asking tag drawn into the original slot counts", { timeout: 30_000 }, async (t) => {
  const browser = await firefox.launch();
  t.after(() => browser.close());
  const page = await browser.newPage();
  const url = "http://localhost/alerts?saved=1";
  for (const where of ["slot", "wrong-parent", "wrong-sibling", "missing"]) {
    await page.setContent(`<main><p id="alert-status">Saving...</p><div><i></i><template data-corten-read-again="1" data-from="${url}"></template></div></main>`);
    const read = await page.evaluateHandle(captureAlertsDraw);
    try {
      const draw = await page.evaluate(({ read, where }) => {
        const status = document.querySelector("p");
        status.replaceWith(status.cloneNode(true));
        const tag = document.querySelector("template");
        const replacement = tag.cloneNode(true);
        tag.replaceWith(replacement);
        if (where === "wrong-parent") document.querySelector("main").append(replacement);
        if (where === "wrong-sibling") document.querySelector("div").prepend(replacement);
        if (where === "missing") replacement.parentNode.removeChild(replacement);
        return read();
      }, { read, where });
      assert.ok(draw && draw.pageTagGone);
      assert.equal(draw.status, "Saving...");
      assert.deepEqual(draw.tags, where === "missing" ? [] : [url]);
      assert.equal(askingInPlace(draw, url), where === "slot", where);
    } finally {
      await read.dispose();
    }
  }
});
