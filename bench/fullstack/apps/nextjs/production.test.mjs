// Build and test each profile separately, with the same PROFILE for both commands.
// Kept separate from fast unit tests because these checks need a built app and Chromium.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer, request } from "node:http";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { chromium } from "@playwright/test";
import { collectBrowserDOM, replayBrowserDOM } from "../../../fullstack-browser/native-browser-dom.mjs";
import { installResourceObserver } from "../../../fullstack-browser/resources.mjs";
import { qualify } from "../../../marketplace/qualify.mjs";
import { startOwner } from "./production-owner.mjs";

const directory = fileURLToPath(new URL(".", import.meta.url));
const fixture = fileURLToPath(new URL("../../../marketplace/fixtures/marketplace.json", import.meta.url));
const itemFixture = fileURLToPath(new URL("./production-item-fixture.json", import.meta.url));
const profile = process.env.PROFILE === "matched" ? "matched" : "";
const loopback = "127.0.0.1";
const appBanner = `Next.js listening on ${loopback}:`;
const upstreamBanner = `Marketplace fixture listening on ${loopback}:`;
const banners = [appBanner, upstreamBanner];
// Five port digits, a possible CR, and one extra character so truncation cannot validate a bad line.
const bannerLimit = Math.max(...banners.map((banner) => banner.length)) + 7;

function portAnnouncements() {
  const seen = new Map();
  let line = "";
  return {
    get: (banner) => seen.get(banner),
    read(part) {
      for (let start = 0; start < part.length;) {
        const newline = part.indexOf("\n", start);
        const end = newline < 0 ? part.length : newline;
        // Keep only enough of a line to recognize or reject a banner, even without a newline.
        line += part.slice(start, Math.min(end, start + bannerLimit - line.length));
        if (newline < 0) break;
        for (const banner of banners) {
          if (!seen.has(banner) && line.startsWith(banner)) seen.set(banner, line.replace(/\r$/, ""));
        }
        line = "";
        start = end + 1;
      }
    },
  };
}

function child(script, args = [], env = {}, externalOwner = false) {
  const environment = { ...globalThis.process.env, ...env };
  for (const [name, value] of Object.entries(environment)) if (value === undefined) delete environment[name];
  const process = spawn(globalThis.process.execPath, [script, ...args], {
    cwd: directory, env: environment, stdio: ["ignore", "pipe", "pipe"], windowsHide: true,
  });
  let log = "";
  const announcements = portAnnouncements();
  for (const stream of [process.stdout, process.stderr]) stream.on("data", (part) => log = (log + part).slice(-16384));
  process.stdout.on("data", (part) => announcements.read(part.toString()));
  process.on("error", (error) => { log = (log + error.message).slice(-16384); });
  const closed = new Promise((resolve) => process.once("close", () => resolve(true)));
  async function closeWithin(ms) {
    let timer;
    try {
      return await Promise.race([closed, new Promise((resolve) => { timer = setTimeout(resolve, ms, false); })]);
    } finally { clearTimeout(timer); }
  }
  const alive = () => process.pid !== undefined && process.exitCode === null && process.signalCode === null;
  function decodePort(line, banner) {
    if (!line) return;
    const text = line.slice(banner.length);
    if (/^[1-9]\d{0,4}$/.test(text) && Number(text) <= 65535) return Number(text);
  }
  const deadline = performance.now() + 30_000;
  return {
    alive, log: () => log, deadline, settled: closeWithin,
    announcedPort: (banner) => decodePort(announcements.get(banner), banner),
    port: async (banner) => {
      // Read the complete banner from this child's own stdout before making any HTTP request.
      for (let left; (left = deadline - performance.now()) > 0;) {
        if (!alive()) {
          assert.ok(await closeWithin(Math.min(1000, left)), "exited child's output did not close before the startup deadline");
          assert.ok(!announcements.get(banner), `child announced a port and then exited: ${log}`);
          assert.fail(`child exited before binding: ${log}`);
        }
        const line = announcements.get(banner);
        if (line) {
          const port = decodePort(line, banner);
          assert.ok(port, "child's listening banner must name a bound port");
          return port;
        }
        await delay(Math.min(25, left));
      }
      assert.fail(`child did not publish its bound port: ${log}`);
    },
    stop: async (stopBy = performance.now() + 5000) => {
      try {
        // An external owner closes the server's lease first, without looking up its PID.
        if (!externalOwner && alive()) process.kill("SIGTERM");
        if (await closeWithin(Math.max(0, Math.min(1500, stopBy - performance.now())))) return;
        if (alive()) process.kill("SIGKILL");
        assert.ok(await closeWithin(Math.max(0, stopBy - performance.now())), "owned child's output did not settle during teardown");
      } finally {
        process.stdout.destroy();
        process.stderr.destroy();
        process.unref();
      }
    },
  };
}

async function ready(base, process, path = "/health/live", readyMs = Infinity) {
  const deadline = Math.min(process.deadline, performance.now() + readyMs);
  for (let left; (left = deadline - performance.now()) > 0;) {
    assert.ok(process.alive(), process.log());
    try {
      const response = await fetch(base + path, { signal: AbortSignal.timeout(Math.min(1000, Math.ceil(left))) });
      await response.text();
      if (response.status === 200 && process.alive() && performance.now() < deadline) return;
    } catch {}
    await delay(Math.max(0, Math.min(250, deadline - performance.now())));
  }
  assert.fail("server did not become live: " + process.log());
}

async function boundApp(app, { path, upstreamPort, readyMs, onBound } = {}) {
  const port = await app.port(appBanner);
  assert.notEqual(port, upstreamPort, "app and upstream own different bound loopback ports");
  onBound?.(port);
  const base = `http://${loopback}:${port}`;
  await ready(base, app, path, readyMs);
  return { base, port };
}

async function verifyPortClosed(port, stopBy) {
  for (let left; (left = stopBy - performance.now()) > 0;) {
    const listening = await new Promise((resolve, reject) => {
      const socket = connect({ host: loopback, port });
      socket.once("connect", () => { socket.destroy(); resolve(true); });
      socket.once("error", (error) => error.code === "ECONNREFUSED" ? resolve(false) : reject(error));
      socket.setTimeout(Math.min(1000, Math.ceil(left)),
        () => socket.destroy(new Error("cleanup connection check timed out")));
    });
    if (!listening) return;
    await delay(Math.max(0, Math.min(25, stopBy - performance.now())));
  }
  assert.fail("npm start's announced port was not confirmed closed within the teardown deadline");
}

async function verifyAppClosed(app, port, stopBy, onClosed) {
  // Teardown can use a valid banner even if the exited launcher refused readiness.
  port ??= app?.announcedPort(appBanner);
  if (port === undefined) return;
  await verifyPortClosed(port, stopBy);
  onClosed?.(port);
}

async function fixtureLifecycle(run, cleanup) {
  const failures = [];
  try { await run(); } catch (error) { failures.push(error); }
  const stopBy = performance.now() + 5000;
  for (const step of cleanup) {
    try { await step(stopBy); } catch (error) { failures.push(error); }
  }
  if (failures.length > 1) {
    throw new AggregateError(failures, "Next.js fixture had multiple failures", { cause: failures[0] });
  }
  if (failures.length) throw failures[0];
}

async function fixtureApp(profile, run, env = {}, npmStart = false,
  { path = "/api/marketplace/item_1", readyMs, onClosed } = {}) {
  const entry = npmStart ? process.env.npm_execpath : "server.mjs";
  assert.ok(entry, "run the normal-start regression through npm run test:production");
  const owner = npmStart ? await startOwner() : undefined;
  let app, port;
  await fixtureLifecycle(async () => {
    app = child(entry, npmStart ? ["start"] : [], {
      NODE_ENV: undefined, NEXT_TELEMETRY_DISABLED: "1", PROFILE: profile,
      PORT: "0", HOSTNAME: loopback, HOSTS: "localhost,127.0.0.1",
      MARKETPLACE_SOURCE: "fixture", MARKETPLACE_FIXTURE_PATH: fixture,
      ITEM_SOURCE: "fixture", FIXTURE_PATH: itemFixture,
      ...env,
      ...(owner ? { CORTEN_NEXT_FIXTURE_OWNER: owner.path, NODE_OPTIONS: [env.NODE_OPTIONS ?? process.env.NODE_OPTIONS,
        `--import=${new URL("./production-owner.mjs", import.meta.url).href}`].filter(Boolean).join(" ") } : {}),
    }, Boolean(owner));
    const { base } = await boundApp(app, { path, readyMs, onBound: (bound) => { port = bound; } });
    await run(base);
  }, [() => owner?.close(), (stopBy) => app?.stop(stopBy),
    (stopBy) => npmStart && verifyAppClosed(app, port, stopBy, onClosed)]);
}

test("only the marked cleanup request returns the scriptless Home shelf", { timeout: 45000 }, async () => {
  await fixtureApp(profile, async (base) => {
    const marked = await fetch(base + "/?marketplace-cleanup=1");
    assert.equal(marked.status, 200);
    const html = await marked.text();
    assert.match(html, /<h1>Popular items<\/h1>/);
    assert.equal((html.match(/href="\/items\/item_\d+"/g) ?? []).length, 50);
    assert.doesNotMatch(html, /<script\b|<link\b[^>]*(?:rel="(?:prefetch|modulepreload)"|as="script")/i);

    for (const path of ["/", "/?marketplace-cleanup=1&extra=1", "/?marketplace-cleanup=2"]) {
      const ordinary = await fetch(base + path);
      assert.equal(ordinary.status, 200);
      const html = await ordinary.text();
      assert.match(html, /<h1>Popular items<\/h1>/);
      assert.match(html, /<script\b/);
    }
  });
});

test("enhanced alert POST returns JSON source failures without changing its session", { timeout: 45000 }, async (t) => {
  const record = { id: "item_1", title: "Synthetic item", subtitle: null, description: "",
    categories: [], badges: [], tags: [], images: [], fields: [], summary: null,
    listings: [], offers: [], contents: [], included_in: [] };
  const upstream = createServer((request, response) => {
    const id = request.url.split("/").at(-1);
    response.setHeader("Content-Type", "application/json");
    if (id === "failed") { response.writeHead(503); response.end('{"error":"unavailable"}'); }
    else if (id === "malformed") response.end('{"id":"malformed"}');
    else if (id === "invalid-json") response.end('{');
    else response.end(JSON.stringify(record));
  });
  await new Promise((resolve) => upstream.listen(0, "127.0.0.1", resolve));
  try {
    await fixtureApp(profile, async (base) => {
      const initial = await fetch(base + "/api/alerts");
      assert.deepEqual(await initial.json(), []);
      const cookie = initial.headers.getSetCookie().map((value) => value.split(";")[0]).join("; ");
      const post = (id) => fetch(`${base}/api/marketplace/${id}/alerts?locale=en-US`, {
        method: "POST", headers: { Origin: base, Cookie: cookie },
        body: new URLSearchParams({ email: "source@example.test", target_price: "1.25" }),
        signal: AbortSignal.timeout(10000),
      });
      const accepted = await post("item_1");
      assert.equal(accepted.status, 200);
      await accepted.json();
      const readback = async () => (await fetch(base + "/api/alerts", { headers: { Cookie: cookie } })).json();
      const expected = [{ item_id: "item_1", email: "source@example.test", target_minor: 125 }];
      assert.deepEqual(await readback(), expected);
      for (const id of ["failed", "malformed", "invalid-json"]) await t.test(id, async () => {
        const response = await post(id);
        const body = await response.text();
        assert.deepEqual(await readback(), expected, "source failure must not append an alert");
        assert.equal(response.status, 502, body);
        assert.match(response.headers.get("content-type"), /application\/json/);
        assert.match(response.headers.get("cache-control"), /no-store/);
        assert.deepEqual(JSON.parse(body), { error: "marketplace source failed" });
        const get = await fetch(`${base}/api/marketplace/${id}`);
        assert.equal(get.status, 502);
        assert.deepEqual(await get.json(), { error: "marketplace source failed" });
      });
    }, { MARKETPLACE_SOURCE: "http", API_BASE: `http://127.0.0.1:${upstream.address().port}` });
  } finally {
    await new Promise((resolve, reject) => upstream.close((error) => error ? reject(error) : resolve()));
  }
});

test("marketplace forms use the configured public origin only on its exact Host", { timeout: 45000 }, async () => {
  const publicOrigin = "https://localhost:8080";
  const form = "email=edge%40example.test&target_price=1.25";
  await fixtureApp(profile, async (base) => {
    const send = (path, headers, body) => new Promise((resolve, reject) => {
      const req = request(new URL(path, base), {
        method: body ? "POST" : "GET", headers, signal: AbortSignal.timeout(5000),
      }, async (res) => {
        try {
          const chunks = [];
          for await (const chunk of res) chunks.push(chunk);
          resolve({ status: res.statusCode, cookie: res.headers["set-cookie"]?.[0], body: Buffer.concat(chunks).toString() });
        } catch (error) { reject(error); }
      });
      req.once("error", reject);
      req.end(body);
    });
    for (const path of ["/marketplace/en-US/item_1", "/api/marketplace/item_1/alerts?locale=en-US"]) {
      for (const [host, origin, site, status, secure] of [
        ["localhost:8080", publicOrigin, "same-origin", 200, true],
        ["localhost:8080", "http://localhost:8080", "same-origin", 403],
        ["localhost:8080", "https://other.invalid", "same-origin", 403],
        ["localhost:8081", publicOrigin, "same-origin", 403],
        ["127.0.0.1:8080", publicOrigin, "same-origin", 403],
        ["localhost:8080", undefined, "same-origin", 403],
        ["localhost:8080", publicOrigin, "cross-site", 403],
        ...(profile === "matched" ? [["other.invalid:8080", publicOrigin, "same-origin", 400]] : []),
        ["127.0.0.1:8080", "http://127.0.0.1:8080", "same-origin", 200, false],
      ]) {
        const claimed = new URL(origin ?? publicOrigin), scheme = claimed.protocol.slice(0, -1);
        const forged = { Forwarded: `host="${claimed.host}";proto=${scheme}`, "X-Forwarded-Host": claimed.host, "X-Forwarded-Proto": scheme };
        const res = await send(path, { Host: host, ...(origin && { Origin: origin }), "Sec-Fetch-Site": site,
          ...(status !== 200 && forged), "Content-Type": "application/x-www-form-urlencoded", "Content-Length": Buffer.byteLength(form) }, form);
        assert.equal(res.status, status, `${path}: ${host} from ${origin} (${site})`);
        if (status !== 200) {
          assert.ok(res.cookie === undefined, "rejected form created a session");
          continue;
        }
        assert.ok(res.cookie?.startsWith("nextjs_alerts="), "accepted form did not set the Next.js alert cookie");
        assert.equal(/;\s*secure\b/i.test(res.cookie), secure);
        const read = await send("/api/alerts", { Host: host, Cookie: res.cookie.split(";")[0] });
        assert.equal(read.status, 200);
        assert.deepEqual(JSON.parse(read.body), [{ item_id: "item_1", email: "edge@example.test", target_minor: 125 }]);
      }
    }
  }, { MARKETPLACE_PUBLIC_ORIGIN: publicOrigin });
});

test(`built ${profile || "default"} artifact preserves native not-found prerendering and rejects mismatched runtime`, () => {
  const manifest = JSON.parse(readFileSync(new URL("./.next/required-server-files.json", import.meta.url), "utf8"));
  assert.equal(manifest.config.env.PROFILE, profile, "test PROFILE must match the independently built artifact");
  const prerender = JSON.parse(readFileSync(new URL("./.next/prerender-manifest.json", import.meta.url), "utf8"));
  assert.equal(Object.hasOwn(prerender.routes, "/_not-found"), !profile, "only the default artifact prerenders its native 404");
  const wrong = spawnSync(process.execPath, ["server.mjs"], {
    cwd: directory, env: { ...process.env, NODE_ENV: undefined, PROFILE: profile ? "" : "matched" }, encoding: "utf8", timeout: 10000, windowsHide: true,
  });
  assert.equal(wrong.status, 1, wrong.stderr);
  assert.match(wrong.stderr, /PROFILE must match the Next build profile/);
});

async function checkStartPages(base, { paths = ["/marketplace/en-US/item_1", "/", "/items/item_1"], timeout = 5000 } = {}) {
  // Leave time for teardown even after a slow startup; the same signal bounds all response bodies.
  const signal = AbortSignal.timeout(timeout);
  for (const path of paths) {
    const response = await fetch(base + path, { signal });
    const html = await response.text();
    assert.equal(response.status, 200, path);
    assert.doesNotMatch(html, /dispatcher\.getOwner/);
    assert.match(html, /<h1\b/);
    if (path === "/") assert.match(html, /href="\/items\/item_1"><strong>Loopback test item<\/strong>/);
    if (path === "/items/item_1") assert.match(html, /<h1[^>]*>Loopback test item<\/h1>/);
  }
}

test(`npm start entry with NODE_ENV unset: ${profile || "defaults"}`, { timeout: 45000 }, async () => {
  // npm does not set NODE_ENV. Exercise its real lifecycle command, not just node server.mjs.
  const { scripts } = JSON.parse(await readFile(new URL("./package.json", import.meta.url), "utf8"));
  assert.equal(scripts.start, "node server.mjs");
  await fixtureApp(profile, checkStartPages, {}, true);
});

test(`npm start entry with NODE_ENV unset: ${profile || "defaults"} cleans up after a stalled item response`,
  { timeout: 45000 }, async () => {
    const seen = [], closedPorts = [];
    const upstream = createServer((req, res) => {
      seen.push(req.url);
      res.writeHead(200, { "Content-Type": "application/json" });
      res.write('{"catalog_item_id":');
      // A setup or deadline regression must not leave the synthetic source open forever.
      const release = setTimeout(() => res.end('"item_1","title":"Loopback test item"}'), 4500);
      res.once("close", () => clearTimeout(release));
    });
    upstream.listen(0, loopback);
    await once(upstream, "listening");
    try {
      await assert.rejects(fixtureApp(profile, (base) => checkStartPages(base, { paths: ["/items/item_1"], timeout: 2500 }),
        { ITEM_SOURCE: "api", API_BASE: `http://${loopback}:${upstream.address().port}` }, true,
        { onClosed: (port) => closedPorts.push(port) }), { name: "TimeoutError" });
      assert.deepEqual(seen, ["/api/discovery/items/item_1"]);
      assert.equal(closedPorts.length, 1, "teardown must confirm the ready app's port closed");
    } finally {
      const closed = once(upstream, "close");
      upstream.close();
      upstream.closeAllConnections();
      await closed;
    }
});

test(`Chromium ${profile || "default"}: native 404 hydration and valid navigation`, { timeout: 60000 }, async () => {
  // Explicit production here keeps the CSP regression independent of the startup regression.
  await fixtureApp(profile, async (base) => {
    const browser = await chromium.launch({ headless: true });
    try {
      const context = await browser.newContext();
      await context.addInitScript(() => {
        globalThis.cspViolations = [];
        document.addEventListener("securitypolicyviolation", (event) => globalThis.cspViolations.push({
          directive: event.effectiveDirective, blocked: event.blockedURI, disposition: event.disposition,
        }));
      });
      const page = await context.newPage(), errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      const healthyPolicy = async (status, path, appRouter = false) => {
        const response = await page.goto(base + path, { waitUntil: "networkidle" });
        assert.equal(response.status(), status, path);
        const policy = response.headers()["content-security-policy"];
        const nonce = policy ? /'nonce-([^']+)'/.exec(policy)?.[1] : "";
        if (profile) {
          assert.doesNotMatch(policy, /unsafe-inline|unsafe-eval/);
          assert.ok(nonce, path);
          assert.equal(response.headers()["x-content-type-options"], "nosniff");
        } else {
          assert.equal(policy, undefined, "default build retains its native, unmodified policy");
          assert.equal(response.headers()["x-content-type-options"], undefined);
        }
        assert.deepEqual(await page.evaluate(() => globalThis.cspViolations), [], path);
        assert.deepEqual(errors, [], path);
        await page.waitForFunction((app) => app
          ? Number.isFinite(globalThis.__hydratedAt) && Array.isArray(globalThis.__next_f)
          : globalThis.next?.router?.isReady, appRouter);
        const scripts = await page.locator("script").evaluateAll((nodes) => nodes.map((node) => ({
          nonce: node.nonce, executable: !node.type || node.type === "module" || node.type.includes("javascript"),
        })));
        for (const script of scripts.filter((script) => script.executable)) assert.equal(script.nonce, nonce, path);
        assert.deepEqual(await page.evaluate(() => globalThis.cspViolations), [], path + " hydrated");
        assert.deepEqual(errors, [], path + " hydrated");
        if (status === 404) assert.equal(await page.getByRole("heading", { name: "Not found", exact: true }).isVisible(), true);
        return nonce;
      };
      const first = await healthyPolicy(404, "/marketplace/en-US/missing");
      const second = await healthyPolicy(404, "/marketplace/fr-FR/missing");
      if (profile) assert.notEqual(first, second, "404 nonces must be fresh, not a build artifact");
      const firstFallback = await healthyPolicy(404, "/missing-app-route", true);
      const secondFallback = await healthyPolicy(404, "/another-missing-app-route", true);
      if (profile) assert.notEqual(firstFallback, secondFallback, "App Router 404 nonces must be fresh");
      await page.getByRole("link", { name: "Card Market", exact: true }).click();
      await page.waitForURL(base + "/");
      await page.getByRole("heading", { name: "Popular items", exact: true }).waitFor();
      await page.locator('a[href="/items/item_1"]').click();
      await page.waitForURL(base + "/items/item_1");
      await page.waitForLoadState("networkidle");
      assert.deepEqual(await page.evaluate(() => globalThis.cspViolations), [], "404 to native App Router navigation");
      assert.deepEqual(errors, []);
      await healthyPolicy(200, "/marketplace/fr-FR/item_1");
      await context.close();
    } finally { await browser.close(); }
  }, { NODE_ENV: "production" });
});

test("Chromium records and replays the Marketplace 404 in both JavaScript modes", { timeout: 60000 }, async () => {
  await fixtureApp(profile, async (base) => {
    const browser = await chromium.launch({ headless: true });
    try {
      for (const javaScriptEnabled of [false, true]) {
        const context = await browser.newContext({ javaScriptEnabled });
        try {
          await context.addInitScript(installResourceObserver);
          const page = await context.newPage(), path = "/marketplace/fr-FR/item_missing";
          assert.equal((await page.goto(base + "/marketplace/en-US/item_1")).status(), 200);
          const response = await page.goto(base + path);
          assert.equal(response.status(), 404);
          assert.equal(page.url(), base + path);
          assert.equal(await page.locator("html").getAttribute("lang"), "en");
          if (javaScriptEnabled) {
            const announcer = 'next-route-announcer [role="alert"][aria-live="assertive"]';
            await page.waitForFunction((selector) => document.querySelector(selector) !== null, announcer);
          }
          assert.equal(await page.getByRole("heading", { name: "Not found", exact: true }).isVisible(), true);
          const scope = await page.evaluate(() => globalThis.__fullstackBrowserAudit.checkpoint().scope);
          const scenario = `fixture-fr-FR-desktop-${javaScriptEnabled ? "js" : "no-js"}`;
          const identity = { context: randomUUID(), case: scenario, action: scenario + "-9", scope,
            originatingResponse: { requestId: randomUUID(), sha256: createHash("sha256").update(await response.body()).digest("hex") } };
          const cdp = await context.newCDPSession(page);
          const frame = await cdp.send("Page.getFrameTree").then(({ frameTree }) => frameTree.frame).finally(() => cdp.detach());
          const observed = await collectBrowserDOM(page, identity);
          assert.equal(observed.failure, null);
          const { observer, readInterval, url } = observed;
          assert.deepEqual(replayBrowserDOM(observed, { ...identity, observer, readInterval, url },
            { frameId: frame.id, loaderId: frame.loaderId }), {
            kind: "missing-item", page: null, error: { code: "not-found", text: "Not found", tag: "h1" },
            articleCount: 0, extractionComplete: true,
          });
          assert.equal((await response.allHeaders())["cache-control"], "private, no-store");
          await page.getByRole("link", { name: "Go to popular items" }).click();
          await page.waitForURL(base + "/");
          await page.getByRole("heading", { name: "Popular items", exact: true }).waitFor();
          const valid = "/marketplace/fr-FR/item_1";
          assert.equal((await page.goto(base + valid)).status(), 200);
          assert.equal(await page.locator("html").getAttribute("lang"), "fr-FR");
          await page.locator(`article.marketplace form[method="post"][action="${valid}"]`).waitFor();
        } finally { await context.close(); }
      }
    } finally { await browser.close(); }
  }, { NODE_ENV: "production" });
});

if (profile) test("native matched bounded production qualification: a failed bind cannot use the existing listener", { timeout: 45000 }, async () => {
  let requests = 0;
  const other = createServer((_req, res) => { requests++; res.end("other listener"); });
  other.listen(0, loopback);
  await once(other, "listening");
  const { port } = other.address();
  try {
    await assert.rejects(fixtureApp(profile, () => assert.fail("occupied port became ready"), {
      PORT: String(port), HOSTS: loopback,
    }), /child exited before binding:[\s\S]*EADDRINUSE/);
    assert.equal(requests, 0, "startup never probed the other listener");
    const stillOwned = await fetch(`http://${loopback}:${port}`, { signal: AbortSignal.timeout(1000) });
    assert.equal(await stillOwned.text(), "other listener");
  } finally { await new Promise((resolve) => other.close(resolve)); }
});

if (profile) test("native matched bounded production qualification: port announcements require a complete line", () => {
  const received = portAnnouncements();
  received.read("noise".repeat(4100) + "\n" + appBanner.slice(0, 10));
  received.read(appBanner.slice(10) + "3456\r");
  assert.equal(received.get(appBanner), undefined);
  received.read("\n" + appBanner + "1234\n");
  assert.equal(received.get(appBanner), appBanner + "3456");
  received.read(upstreamBanner + "65432" + " ".repeat(1000) + "\n");
  assert.ok(received.get(upstreamBanner).length > upstreamBanner.length + 5, "an oversized line cannot turn into a valid banner");
});

if (profile) test("native matched bounded production qualification: a dead child cannot advertise readiness", { timeout: 10000 }, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), "nextjs-banner-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const receipt = join(directory, "port");
  const app = child("-e", [`
    const server = require("node:net").createServer();
    server.listen(0, ${JSON.stringify(loopback)}, () => {
      const port = String(server.address().port);
      require("node:fs").writeFileSync(${JSON.stringify(receipt)}, port, { flag: "wx" });
      process.stdout.write(${JSON.stringify(appBanner)} + port + "\\r\\n");
      process.stdout.write("noise".repeat(4100) + "\\n", () => process.exit(1));
    });
  `]);
  const confirmed = [];
  await assert.rejects(fixtureLifecycle(async () => {
    assert.ok(await app.settled(5000), "the stand-in did not exit");
    assert.ok(!app.log().includes(appBanner), "the bounded log still includes the early banner");
    await boundApp(app, { onBound: () => assert.fail("dead app became ready") });
  }, [(stopBy) => app.stop(stopBy), (stopBy) => verifyAppClosed(app, undefined, stopBy, (port) => confirmed.push(port))]),
  /child announced a port and then exited/);
  assert.deepEqual(confirmed, [Number(await readFile(receipt, "utf8"))], "teardown verified the actual bound port");
});

if (profile) test("native matched bounded production qualification: teardown preserves the startup failure", async () => {
  const primary = new Error("readiness refused");
  const launcher = new Error("launcher did not settle");
  const closure = new Error("port closure unconfirmed");
  await assert.rejects(fixtureLifecycle(() => { throw primary; }, [
    () => { throw launcher; },
    () => { throw closure; },
  ]), (error) => {
    assert.ok(error instanceof AggregateError);
    assert.equal(error.cause, primary);
    assert.deepEqual(error.errors, [primary, launcher, closure]);
    return true;
  });
});

if (profile) test("native matched bounded production qualification: an orphan server without a port follows its original owner", { timeout: 15000 }, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), "nextjs-owner-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const receipt = join(directory, "exit");
  const module = new URL("./production-owner.mjs", import.meta.url).href;
  const leaf = `import { writeFileSync } from "node:fs";
import { exitOnOwnerClose } from ${JSON.stringify(module)};
process.on("exit", (code) => writeFileSync(${JSON.stringify(receipt)}, String(code), { flag: "wx" }));
setTimeout(() => process.exit(91), 10000);
await exitOnOwnerClose(process.env.CORTEN_NEXT_FIXTURE_OWNER);
process.send("server waiting for owner");`;
  const launch = `const leaf = require("node:child_process").spawn(process.execPath,
    ["--input-type=module", "-e", ${JSON.stringify(leaf)}], { stdio: [0, 1, 2, "ipc"], detached: true, windowsHide: true });
leaf.once("message", (message) => { console.log(message); leaf.disconnect(); leaf.unref(); });`;
  const owner = await startOwner();
  let app;
  try {
    app = child("-e", [launch], { CORTEN_NEXT_FIXTURE_OWNER: owner.path }, true);
    const bound = performance.now() + 5000;
    while ((app.alive() || !app.log().includes("server waiting for owner")) && performance.now() < bound) await delay(10);
    assert.ok(!app.alive() && app.log().includes("server waiting for owner"), app.log());
    await assert.rejects(readFile(receipt), { code: "ENOENT" });
  } finally {
    try { await owner.close(); }
    finally { await app?.stop(); }
  }
  // Windows can close the parent's output on its exit. Use a receipt from the
  // server's own exit, not that output or a recycled numeric PID.
  const stopBy = performance.now() + 2000;
  let status;
  do {
    try { status = await readFile(receipt, "utf8"); }
    catch (error) { if (error.code !== "ENOENT") throw error; }
    if (status) break;
    await delay(10);
  } while (performance.now() < stopBy);
  assert.equal(status, "0", "the server exited when its owner disconnected, not at its fallback deadline");
});

if (profile) test("native matched bounded production qualification: a stuck server before binding follows its owner", { timeout: 15000 }, async () => {
  const owner = await startOwner();
  const module = new URL("./production-owner.mjs", import.meta.url).href;
  let app;
  try {
    app = child("--input-type=module", ["-e", `
      import { writeSync } from "node:fs";
      import { exitOnOwnerClose } from ${JSON.stringify(module)};
      await exitOnOwnerClose(process.env.CORTEN_NEXT_FIXTURE_OWNER);
      writeSync(1, "server stuck before binding\\n");
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 10000);
    `], { CORTEN_NEXT_FIXTURE_OWNER: owner.path });
    const bound = performance.now() + 5000;
    while (app.alive() && !app.log().includes("server stuck before binding") && performance.now() < bound) await delay(10);
    assert.ok(app.alive() && app.log().includes("server stuck before binding"), app.log());
  } finally {
    try {
      await owner.close();
      if (app) assert.ok(await app.settled(1500), "stuck server survived owner disconnect");
    } finally { await app?.stop(); }
  }
});

if (profile) test("native matched bounded production qualification: npm start closes a bound but unready server", { timeout: 45000 }, async () => {
  const closed = [];
  await assert.rejects(fixtureApp(profile, () => assert.fail("missing item became ready"), {}, true, {
    path: "/api/marketplace/no-such-item", readyMs: 700, onClosed: (port) => closed.push(port),
  }), /server did not become live:.*Next.js listening on 127\.0\.0\.1:\d+/s);
  assert.equal(closed.length, 1, "teardown did not confirm that the announced port had closed");
});

for (const source of profile ? ["fixture", "api"] : []) {
  test(`native matched bounded production qualification: ${source}`, { timeout: 150000 }, async () => {
    const upstream = child("production-fixture-upstream.mjs", [], { MARKETPLACE_FIXTURE_PATH: fixture });
    let app;
    try {
      const upstreamPort = await upstream.port(upstreamBanner);
      const upstreamBase = `http://${loopback}:${upstreamPort}`;
      app = child("server.mjs", [], {
        NODE_ENV: undefined, NEXT_TELEMETRY_DISABLED: "1", PROFILE: "matched", HOSTNAME: loopback,
        PORT: "0", HOSTS: "localhost,127.0.0.1", MAX_CONNECTIONS: "1000",
        API_BASE: upstreamBase, MARKETPLACE_SOURCE: source, MARKETPLACE_FIXTURE_PATH: fixture,
      });
      const { base } = await boundApp(app, { upstreamPort });
      const result = await qualify({ base, source, upstream: upstreamBase });
      await mkdir(new URL("./work/", import.meta.url), { recursive: true });
      await writeFile(new URL(`./work/bounded-qualification-${source}.json`, import.meta.url), JSON.stringify(result, null, 2));
      assert.deepEqual(result.missing, []);
      assert.equal(result.cells.json405, "405 json");
      assert.equal(result.eligible, true);
      assert.ok(result.unmeasured.includes("connectionCap"));
      const record = "/api/marketplace/item_1";
      const alert = record + "/alerts";
      const post = (path) => fetch(base + path, {
        method: "POST", headers: { Origin: base },
        body: new URLSearchParams({ email: "method@example.test", target_price: "1.25" }),
        signal: AbortSignal.timeout(5000),
      });
      for (const send of [
        () => fetch(base + record, { method: "POST", signal: AbortSignal.timeout(5000) }),
        () => post(record + "?locale=en-US"),
        () => fetch(base + record, { method: "POST", headers: { "Content-Type": "application/json" },
          body: "{", signal: AbortSignal.timeout(5000) }),
      ]) {
        const refused = await send();
        assert.equal(refused.status, 405, "POST is not a method of the JSON record resource");
        assert.equal(refused.headers.get("allow"), "GET, HEAD");
        assert.deepEqual(await refused.json(), { error: "method not allowed" });
        assert.deepEqual(refused.headers.getSetCookie(), []);
      }
      const put = await fetch(base + alert + "?locale=en-US", {
        method: "PUT", headers: { Origin: base },
        body: new URLSearchParams({ email: "method@example.test", target_price: "1.25" }),
        signal: AbortSignal.timeout(5000),
      });
      assert.equal(put.status, 405);
      assert.equal(put.headers.get("allow"), "POST");
      assert.deepEqual(await put.json(), { error: "method not allowed" });
      assert.deepEqual(put.headers.getSetCookie(), []);
      const malformed = await fetch(base + alert + "?locale=en-US", {
        method: "PUT", headers: { Origin: base, "Content-Type": "application/json" },
        body: "{", signal: AbortSignal.timeout(5000),
      });
      assert.equal(malformed.status, 400, "the write route keeps Next's native malformed-body rejection");
      await malformed.text();
      assert.deepEqual(malformed.headers.getSetCookie(), []);
      const badInput = await post(alert);
      assert.equal(badInput.status, 400, "the write resource accepts POST but requires a locale");
      assert.deepEqual(await badInput.json(), { error: "Unsupported locale" });
      assert.deepEqual(badInput.headers.getSetCookie(), []);
      const accepted = await post(alert + "?locale=en-US");
      assert.equal(accepted.status, 200);
      assert.match((await accepted.json()).message, /method@example\.test/);
      const cookie = accepted.headers.getSetCookie().map((value) => value.split(";")[0]).join("; ");
      assert.ok(cookie);
      const readback = await fetch(base + "/api/alerts", { headers: { Cookie: cookie }, signal: AbortSignal.timeout(5000) });
      assert.equal(readback.status, 200);
      assert.deepEqual(await readback.json(), [{ item_id: "item_1", email: "method@example.test", target_minor: 125 }]);
      const first = await fetch(base + "/marketplace/fr-FR/item_1", {
        headers: { "x-nonce": "attacker", "content-security-policy": "script-src * 'unsafe-eval'" },
      });
      const html = await first.text();
      assert.equal(first.status, 200);
      assert.match(html, /<html[^>]*lang="fr-FR"/);
      const nonce = /'nonce-([^']+)'/.exec(first.headers.get("content-security-policy"))?.[1];
      assert.ok(nonce, "native page policy must carry its nonce");
      assert.notEqual(nonce, "attacker");
      const scripts = [...html.matchAll(/<script\b[^>]*>/g)];
      assert.ok(scripts.length > 0, "Next's native scripts must remain present");
      for (const [tag] of scripts) assert.ok(tag.includes(`nonce="${nonce}"`), "Next script missing document nonce");
      const live = await fetch(base + "/health/live", { signal: AbortSignal.timeout(5000) });
      assert.equal(live.status, 200);
      assert.equal(await live.text(), "ok");
      console.log(`${source}: bounded qualification passed. Connection-flood resistance: not measured.`);
    } finally { await Promise.all([app?.stop(), upstream.stop()]); }
  });
}
