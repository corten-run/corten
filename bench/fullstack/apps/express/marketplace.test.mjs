// The Express app's own tests (node --test, with the app's dependencies installed): formatting,
// the page's rows and links, the cross-site post check, and both sources, each read per request.
import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer, request } from "node:http";
import { spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { readNativeRecord } from "./lib/native-record.mjs";

const record = {
  id: "item_1", title: '<script>&"{price}', subtitle: "", description: "<b>Data</b>",
  categories: [{ name: "Cards", slug: "cards" }], badges: ["Rare"], tags: ["foil"],
  images: ["/one.webp", "/two.webp"], fields: [{ name: "Set", value: "Ember" }],
  summary: { lowest_minor: -123450, count: 1000000, quantity: 1234 },
  listings: [
    { id: "a", seller: "Alice", rating_hundredths: 425, reviews: 1234, condition: "NM", ships_from: "US", quantity: 2, price_minor: 100 },
    { id: "b", seller: "Alice B", rating_hundredths: 499, reviews: 0, condition: "NM", ships_from: "DE", quantity: 1000, price_minor: 100 },
    { id: "c", seller: "bob", rating_hundredths: null, reviews: 1, condition: "", ships_from: "FR", quantity: 0, price_minor: null },
    { id: "d", seller: "Alice", rating_hundredths: 0, reviews: 2, condition: "NM", ships_from: "US", quantity: 1, price_minor: -1 },
  ],
  offers: Array.from({ length: 7 }, (_, i) => ({ id: "offer_" + i, buyer: "Buyer", condition: "NM", quantity: 1000, price_minor: i === 0 ? null : i })),
  contents: [{ id: "line_1", item_id: "item/2", title: "Other", quantity: 1000 }],
  included_in: [{ id: "line_2", item_id: "item_3", title: "Bundle", quantity: 2 }],
};
const spaces = (value) => value.replace(/[\u00a0\u202f]/g, " ");

/** Starts the app as the image does (node server.mjs) with `env`, and runs `body` against it. */
async function serving(env, body) {
  const probe = createServer().listen(0, "127.0.0.1");
  await once(probe, "listening");
  const port = probe.address().port;
  await new Promise((resolve) => probe.close(resolve));
  const child = spawn(process.execPath, ["server.mjs"], { cwd: fileURLToPath(new URL(".", import.meta.url)),
    env: { ...process.env, MARKETPLACE_SOURCE: "", MARKETPLACE_PUBLIC_ORIGIN: "", ...env, PORT: String(port) }, stdio: ["ignore", "pipe", "inherit"] });
  try {
    const [line] = await Promise.race([once(child.stdout, "data"), once(child, "exit").then(([code]) => { throw new Error(`the app exited with ${code}`); })]);
    assert.match(String(line), /listening/);
    return await body(`http://127.0.0.1:${port}`);
  } finally {
    child.kill();
    if (child.exitCode === null) await once(child, "exit");
  }
}

test("the lean catalog adds document headers to HTML, not the record API", async () => {
  const root = await mkdtemp(join(tmpdir(), "express-catalog-headers-"));
  const file = join(root, "catalog.json");
  try {
    const item = { id: "record_1", title: "Record", subtitle: "", description: "", fields: [], tags: [], related: [] };
    await writeFile(file, JSON.stringify({ record_1: item }));
    for (const profile of ["catalog-lean", "defaults"]) {
      await serving({ PROFILE: profile, CATALOG_SOURCE: "fixture", CATALOG_FIXTURE_PATH: file }, async (base) => {
        const page = await fetch(base + "/catalog/record_1");
        assert.equal(page.status, 200);
        assert.ok((await page.text()).includes("Catalog record"));
        assert.equal(page.headers.has("content-security-policy"), profile === "catalog-lean");
        if (profile === "catalog-lean") assert.equal(page.headers.get("cross-origin-opener-policy"), "same-origin");
        const json = await fetch(base + "/api/catalog/record_1");
        assert.equal(json.status, 200);
        assert.deepEqual(await json.json(), item);
        assert.equal(json.headers.has("content-security-policy"), false);
      });
    }
  } finally { await rm(root, { recursive: true, force: true }); }
});

// Node's fetch replaces Host. Use an actual HTTP request for authority/forwarding probes.
const native = (url, options = {}, body) => new Promise((resolve, reject) => {
  const req = request(url, { ...options, signal: AbortSignal.timeout(2000) }, (res) => {
    let text = "";
    res.setEncoding("utf8");
    res.on("data", (chunk) => text += chunk);
    res.on("error", reject);
    res.on("end", () => resolve(new Response(text, { status: res.statusCode, headers: res.headers })));
  });
  req.on("error", reject);
  req.end(body);
});

test("matched HOSTS and liveness are native, bounded and independent of the record source", async () => {
  await serving({ PROFILE: "matched", HOSTS: "app.example.test,.shop.example.test,fsw-target", API_BASE: "http://127.0.0.1:1" }, async (base) => {
    const get = (path, host, extra = {}) => native(base + path, { headers: { host, ...extra } });
    assert.equal((await get("/", "unknown.invalid")).status, 400);
    assert.equal((await get("/health/live", "unknown.invalid")).status, 400);
    for (const host of ["APP.example.test", "app.example.test:8443", "shop.example.test", "a.shop.example.test:8080", "localhost", "127.0.0.1:8080", "[::1]:8080", "fsw-target:8080"]) {
      const response = await get("/health/live", host);
      assert.equal(response.status, 200, host);
      assert.equal(await response.text(), "OK");
      assert.ok(response.headers.get("content-security-policy"));
    }
    for (const host of ["evilshop.example.test", "shop.example.test.evil.invalid", "unknown.invalid:8080", "app.example.test@evil.invalid", "app.example.test/path"]) {
      assert.equal((await get("/health/live", host)).status, 400, host);
    }
    assert.equal((await get("/health/not-a-real-check", "app.example.test")).status, 404);
    assert.equal((await get("/", "unknown.invalid", { "x-forwarded-host": "app.example.test" })).status, 400);
    assert.equal((await get("/", "app.example.test", { "x-forwarded-host": "unknown.invalid" })).status, 200);
    // The edge's rewritten Host is allowed, but it conveys no authenticated public origin.
    const response = await native(base + "/marketplace/en-US/item_1", { method: "POST",
      headers: { host: "fsw-target:8080", origin: "https://app.example.test", "x-forwarded-host": "app.example.test", "x-forwarded-proto": "https",
        "content-type": "application/x-www-form-urlencoded" } }, new URLSearchParams({ email: "a@example.test", target_price: "1" }).toString());
    assert.equal(response.status, 403, "untrusted forwarding headers must not bypass origin protection");
    assert.equal((await fetch(base + "/health/live", { method: "POST" })).status, 404);
  });
  await serving({ PROFILE: "", HOSTS: "app.example.test" }, async (base) => {
    assert.equal((await native(base, { headers: { host: "unknown.invalid" } })).status, 200);
    assert.equal((await fetch(base + "/health/live")).status, 404);
  });
});

test("a configured TLS origin applies only at its public authority", async () => {
  const root = await mkdtemp(join(tmpdir(), "express-public-origin-"));
  const fixture = join(root, "marketplace.json"), host = "localhost:8080", origin = `https://${host}`;
  try {
    await writeFile(fixture, JSON.stringify({ item_1: record }));
    await serving({ PROFILE: "matched", MARKETPLACE_SOURCE: "fixture", MARKETPLACE_FIXTURE_PATH: fixture, MARKETPLACE_PUBLIC_ORIGIN: origin }, async (base) => {
      const body = new URLSearchParams({ email: "a@example.test", target_price: "1.00" }).toString();
      const submit = (authority, from, extra = {}) => native(base + "/marketplace/en-US/item_1", { method: "POST",
        headers: { host: authority, ...(from === undefined ? {} : { origin: from }), "content-type": "application/x-www-form-urlencoded",
          "content-length": Buffer.byteLength(body), "sec-fetch-site": "same-origin", ...extra } }, body);
      const edge = await submit(host, origin);
      assert.equal(edge.status, 200);
      assert.match(edge.headers.get("set-cookie"), /; Secure(?:;|$)/);
      const direct = await submit(new URL(base).host, base);
      assert.equal(direct.status, 200);
      assert.doesNotMatch(direct.headers.get("set-cookie"), /; Secure(?:;|$)/);
      for (const from of ["https://other.invalid", `http://${host}`, "https://localhost:8081"]) {
        assert.equal((await submit(host, from, { "x-forwarded-host": new URL(from).host, "x-forwarded-proto": new URL(from).protocol.slice(0, -1) })).status, 403);
      }
      assert.equal((await submit(host)).status, 403);
      assert.equal((await submit(host, [origin, origin])).status, 403);
      assert.equal((await submit(host, origin, { "sec-fetch-site": "cross-site" })).status, 403);
      assert.equal((await submit(new URL(base).host, origin, { "x-forwarded-host": host, "x-forwarded-proto": "https" })).status, 403);
    });
  } finally { await rm(root, { recursive: true, force: true }); }
});

test("Intl formats signed money, half-up ratings, grouped counts and the listing plural", async () => {
  const model = await import("./lib/marketplace.mjs");
  const prices = [0, 1, 10, 125, 123450, 123456789, -123450];
  const expected = {
    "en-US": ["$0.00", "$0.01", "$0.10", "$1.25", "$1,234.50", "$1,234,567.89", "-$1,234.50"],
    "fr-FR": ["0,00 $US", "0,01 $US", "0,10 $US", "1,25 $US", "1 234,50 $US", "1 234 567,89 $US", "-1 234,50 $US"],
    "de-DE": ["0,00 $", "0,01 $", "0,10 $", "1,25 $", "1.234,50 $", "1.234.567,89 $", "-1.234,50 $"],
  };
  for (const locale of Object.keys(expected)) {
    const f = model.formatters(locale);
    assert.deepEqual(prices.map((n) => spaces(f.money.format(n / 100))), expected[locale]);
    assert.deepEqual([0, 400, 425, 475, 499].map((n) => f.rating.format(n / 100)),
      locale === "en-US" ? ["0", "4", "4.3", "4.8", "5"] : ["0", "4", "4,3", "4,8", "5"]);
    const view = model.pageModel(locale, record, model.readQuery({}), null);
    const word = locale === "fr-FR" ? "d’annonces" : locale === "de-DE" ? "Angebote" : "listings";
    assert.equal(spaces(view.summary.count), spaces(f.count.format(1000000)) + " " + word);
    const decimal = locale === "en-US" ? "." : ",";
    assert.equal(model.targetAmount(locale, "1234" + decimal + "50"), 1234.5);
    for (const bad of ["", "0", "-1", "NaN", "Infinity", "1e3", "12wrong", locale === "en-US" ? "1,50" : "1.50"]) {
      assert.equal(model.targetAmount(locale, bad), null, bad);
    }
    assert.equal(model.alertMessage(locale, record.title, "bad", "1"), f.labels.invalid_email);
    const message = model.alertMessage(locale, "{email} $&", "a@example.test", "1234" + decimal + "50");
    assert.ok(message.includes("{email} $&") && message.includes(f.money.format(1234.5)), message);
  }
  for (const locale of ["en", "en-us", "__proto__", "toString"]) assert.equal(model.isLocale(locale), false);
});

test("accepted decimal targets retain exact minor units at the safe-integer boundary in every locale", async () => {
  const { alertResult, formatters } = await import("./lib/marketplace.mjs");
  for (const locale of ["en-US", "fr-FR", "de-DE"]) {
    const decimal = locale === "en-US" ? "." : ",";
    for (const [digits, expected] of [["0.01", 1], ["1.1", 110], ["0001.01", 101],
      ["90071992547409.89", 9007199254740989], ["90071992547409.90", 9007199254740990],
      ["90071992547409.91", Number.MAX_SAFE_INTEGER]]) {
      const result = alertResult(locale, "Title", "a@example.test", digits.replace(".", decimal));
      assert.equal(result.targetMinor, expected, `${locale}: ${digits}`);
      assert.ok(result.message.includes(formatters(locale).money.format(digits)), result.message);
    }
    for (const digits of ["0", "0.00", "0.001", "90071992547409.92", "90071992547410", "9999999999999999999999999999999"]) {
      const result = alertResult(locale, "Title", "a@example.test", digits.replace(".", decimal));
      assert.equal(result.targetMinor, null, `${locale}: ${digits}`);
      assert.equal(result.message, formatters(locale).labels.invalid_price);
    }
  }
});

test("listings sort by price, stable, missing last, and filter by a case-sensitive prefix", async () => {
  const { readQuery, sortedListings } = await import("./lib/marketplace.mjs");
  const ids = (query) => sortedListings(record, readQuery(query)).map((row) => row.id);
  assert.deepEqual(ids({}), ["d", "a", "b", "c"]);
  assert.deepEqual(ids({ sort: "desc" }), ["a", "b", "d", "c"]);
  assert.deepEqual(ids({ seller: "Alice B" }), ["b"]);
  assert.deepEqual(ids({ seller: "alice" }), []);
  assert.deepEqual(record.listings.map((row) => row.id), ["a", "b", "c", "d"]);
});

test("accepted forms persist in a server-issued session, with independent readback and atomic appends", async () => {
  const directory = await mkdtemp(join(tmpdir(), "marketplace-alerts-express-"));
  const path = join(directory, "marketplace.json");
  try {
    await writeFile(path, JSON.stringify({ item_1: record }));
    for (const profile of ["", "matched"]) await serving({ MARKETPLACE_SOURCE: "fixture", MARKETPLACE_FIXTURE_PATH: path, PROFILE: profile }, async (base) => {
      const read = async (cookie = "") => {
        const response = await fetch(`${base}/api/alerts`, { headers: { cookie } });
        assert.equal(response.status, 200);
        assert.equal(response.headers.get("cache-control"), "no-store");
        assert.equal(response.headers.get("set-cookie"), null);
        return response.json();
      };
      const post = (locale, fields, cookie = "", headers = {}, id = "item_1") => fetch(`${base}/marketplace/${locale}/${id}`, {
        method: "POST", headers: { origin: base, cookie, ...headers }, body: new URLSearchParams(fields),
      });
      const chosenCookie = "marketplace-alerts=" + "0".repeat(64);
      assert.deepEqual(await read(), []);
      assert.deepEqual(await read(chosenCookie), []);
      const invalidFresh = await post("en-US", { email: "bad", target_price: "1" });
      assert.equal(invalidFresh.status, 200);
      assert.equal(invalidFresh.headers.get("set-cookie"), null);
      assert.deepEqual(await read(), []);
      const first = await post("en-US", { email: "first@example.test", target_price: "12.50" }, chosenCookie);
      assert.equal(first.status, 200);
      const setCookie = first.headers.get("set-cookie");
      assert.match(setCookie, /HttpOnly/i);
      assert.match(setCookie, /SameSite=Lax/i);
      assert.match(setCookie, /Path=\//i);
      const cookie = setCookie.split(";")[0];
      assert.notEqual(cookie, chosenCookie);
      const expected = [{ item_id: "item_1", email: "first@example.test", target_minor: 1250 }];
      assert.deepEqual(await read(cookie), expected);
      for (const locale of ["fr-FR", "de-DE"]) {
        const email = `${locale}@example.test`;
        const response = await post(locale, { email, target_price: "1234,50" }, cookie);
        assert.equal(response.status, 200);
        assert.equal(response.headers.get("set-cookie"), null);
        expected.push({ item_id: "item_1", email, target_minor: 123450 });
        assert.deepEqual(await read(cookie), expected);
        for (const fields of [{}, { email: "bad", target_price: "1" }, { email, target_price: "0" }, { email, target_price: "1.50" }]) {
          assert.equal((await post(locale, fields, cookie)).status, 200);
          assert.deepEqual(await read(cookie), expected);
        }
      }
      for (const locale of ["en-US", "fr-FR", "de-DE"]) {
        for (const cents of ["89", "90", "91"]) {
          const email = `${locale}-${cents}@example.test`;
          const target = `90071992547409${locale === "en-US" ? "." : ","}${cents}`;
          const response = await post(locale, { email, target_price: target }, cookie);
          assert.equal(response.status, 200);
          expected.push({ item_id: "item_1", email, target_minor: 9007199254740900 + Number(cents) });
          assert.deepEqual(await read(cookie), expected);
        }
        const response = await post(locale, { email: "overflow@example.test", target_price: `90071992547409${locale === "en-US" ? "." : ","}92` }, cookie);
        assert.equal(response.status, 200);
        const { formatters } = await import("./lib/marketplace.mjs");
        assert.ok((await response.text()).includes(formatters(locale).labels.invalid_price));
        assert.deepEqual(await read(cookie), expected);
      }
      for (const headers of [{ origin: "https://attacker.test" }, { "sec-fetch-site": "cross-site" }]) {
        assert.equal((await post("en-US", { email: "evil@example.test", target_price: "1" }, cookie, headers)).status, 403);
      }
      assert.equal((await post("en-US", { email: "missing@example.test", target_price: "1" }, cookie, {}, "missing")).status, 404);
      assert.equal((await post("es-ES", { email: "badlocale@example.test", target_price: "1" }, cookie)).status, 400);
      assert.deepEqual(await read(cookie), expected);
      const other = await post("en-US", { email: "other@example.test", target_price: "2" });
      const otherCookie = other.headers.get("set-cookie").split(";")[0];
      assert.notEqual(otherCookie, cookie);
      assert.deepEqual(await read(otherCookie), [{ item_id: "item_1", email: "other@example.test", target_minor: 200 }]);
      const emails = Array.from({ length: 24 }, (_, i) => `concurrent-${i}@example.test`);
      await Promise.all(emails.map(async (email) => {
        assert.equal((await post("en-US", { email, target_price: "3.25" }, cookie)).status, 200);
        const snapshot = await read(cookie);
        assert.deepEqual(snapshot.slice(0, expected.length), expected);
        assert.equal(new Set(snapshot.map((row) => row.email)).size, snapshot.length);
      }));
      const rows = await read(cookie);
      assert.equal(rows.length, expected.length + emails.length);
      assert.deepEqual(rows.slice(expected.length).map((row) => row.email).sort(), emails.sort());
      assert.ok(rows.slice(expected.length).every((row) => row.item_id === "item_1" && row.target_minor === 325));
      assert.deepEqual(await read(cookie), rows);
      for (let count = 1; count <= 2; count++) {
        assert.equal((await post("en-US", { email: "repeat@example.test", target_price: "4" }, cookie)).status, 200);
        const repeated = await read(cookie);
        assert.equal(repeated.length, rows.length + count);
        assert.deepEqual(repeated.at(-1), { item_id: "item_1", email: "repeat@example.test", target_minor: 400 });
      }
      assert.deepEqual(await read(), []);
      assert.deepEqual(await read(chosenCookie), []);
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test("the fixture is read once at startup; pages are escaped, localized and refuse a cross-site post", async () => {
  const directory = await mkdtemp(join(tmpdir(), "marketplace-express-"));
  const path = join(directory, "marketplace.json");
  try {
    await writeFile(path, JSON.stringify({ item_1: record }));
    await serving({ MARKETPLACE_SOURCE: "fixture", MARKETPLACE_FIXTURE_PATH: path }, async (base) => {
      // Read at startup: the file is gone before the first request.
      await rm(path);
      for (const locale of ["en-US", "fr-FR", "de-DE"]) {
        const page = await fetch(`${base}/marketplace/${locale}/item_1`);
        const html = await page.text();
        assert.equal(page.status, 200);
        assert.ok(html.includes(`<html lang="${locale}">`));
        assert.ok(html.includes("&lt;script&gt;&amp;&#34;{price}") && !html.includes("<script>&"));
        assert.equal(html.match(/data-offer-id=/g)?.length, 5);
        assert.equal(html.match(/data-listing-id=/g)?.length, 4);
        assert.ok(html.includes(`href="/marketplace/${locale}/item%2F2">Other</a> × `));
        assert.ok(html.includes("offers=all"));
        const all = await (await fetch(`${base}/marketplace/${locale}/item_1?offers=all`)).text();
        assert.equal(all.match(/data-offer-id=/g)?.length, 7);
        assert.ok(!all.includes('class="marketplace__more"'));
        const target = locale === "en-US" ? "12.50" : "12,50";
        const form = { email: "<a>@b", target_price: target };
        const posted = await fetch(`${base}/marketplace/${locale}/item_1`, { method: "POST", body: new URLSearchParams(form) });
        assert.equal(posted.status, 200);
        assert.ok((await posted.text()).includes("&lt;a&gt;@b"));
        for (const headers of [{ origin: "http://attacker.test" }, { "sec-fetch-site": "cross-site" }]) {
          const refused = await fetch(`${base}/marketplace/${locale}/item_1`, { method: "POST", headers, body: new URLSearchParams(form) });
          assert.equal(refused.status, 403);
        }
        const same = await fetch(`${base}/marketplace/${locale}/item_1`, { method: "POST", headers: { origin: base }, body: new URLSearchParams(form) });
        assert.equal(same.status, 200);
      }
      assert.deepEqual(await (await fetch(`${base}/api/marketplace/item_1`)).json(), record);
      assert.equal((await fetch(`${base}/marketplace/es-ES/item_1`)).status, 400);
      for (const missing of ["/marketplace/en-US/missing", "/api/marketplace/missing"]) assert.equal((await fetch(base + missing)).status, 404);
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test("the API source fetches once per request, encodes the ID, follows no redirect and fails a non-2xx", async () => {
  const requests = [];
  let status = 200;
  const upstream = createServer((request, response) => {
    requests.push(request.url);
    if (request.url.endsWith("/target")) return response.end(JSON.stringify(record));
    if (status === 302) {
      response.writeHead(302, { Location: "/marketplace/records/target" });
      return response.end();
    }
    response.writeHead(status, { "Content-Type": "application/json" });
    response.end(JSON.stringify({ ...record, title: String(requests.length) }));
  });
  upstream.listen(0, "127.0.0.1");
  await once(upstream, "listening");
  try {
    await serving({ API_BASE: `http://127.0.0.1:${upstream.address().port}` }, async (base) => {
      assert.equal((await (await fetch(`${base}/api/marketplace/item%2F1`)).json()).title, "1");
      assert.equal((await (await fetch(`${base}/api/marketplace/item%2F1`)).json()).title, "2");
      assert.ok((await (await fetch(`${base}/marketplace/en-US/item_1`)).text()).includes("<h1>3</h1>"));
      assert.deepEqual(requests, ["/marketplace/records/item%2F1", "/marketplace/records/item%2F1", "/marketplace/records/item_1"]);
      const accepted = await fetch(`${base}/marketplace/en-US/item_1`, {
        method: "POST", body: new URLSearchParams({ email: "api@example.test", target_price: "12.50" }),
      });
      assert.equal(accepted.status, 200);
      const cookie = accepted.headers.get("set-cookie").split(";")[0];
      const beforeRead = requests.length;
      assert.deepEqual(await (await fetch(`${base}/api/alerts`, { headers: { cookie } })).json(),
        [{ item_id: "item_1", email: "api@example.test", target_minor: 1250 }]);
      assert.equal(requests.length, beforeRead, "independent readback must not fetch the record source");
      status = 404;
      assert.equal((await fetch(`${base}/marketplace/en-US/item_1`)).status, 404);
      for (status of [302, 503]) {
        requests.length = 0;
        assert.ok((await fetch(`${base}/marketplace/en-US/item_1`)).status >= 500);
        assert.deepEqual(requests, ["/marketplace/records/item_1"]);
      }
    });
  } finally {
    upstream.closeAllConnections();
    await new Promise((resolve) => upstream.close(resolve));
  }
});

test("native record transport accepts only an unambiguous identity response", async (t) => {
  const body = JSON.stringify(record);
  for (const [name, encoding, bytes, accepted] of [
    ["implicit identity", undefined, body, true],
    ["explicit identity", "IdEnTiTy", body, true],
    ["false gzip declaration", "gzip", body, false],
    ["actual gzip", "gzip", gzipSync(body), false],
    ["stalled gzip", "gzip", null, false],
    ["duplicate headers", ["identity", "identity"], body, false],
    ["coding list", "identity, identity", body, false],
    ["empty declaration", "", body, false],
  ]) await t.test(name, async () => {
    const requests = [];
    let parsed = 0, closed;
    const upstream = createServer((req, res) => {
      requests.push([req.method, req.headers["accept-encoding"]]);
      if (encoding !== undefined) res.setHeader("Content-Encoding", encoding);
      if (bytes === null) {
        closed = once(req.socket, "close", { signal: AbortSignal.timeout(2000) });
        res.flushHeaders();
      } else res.end(bytes);
    }).listen(0, "127.0.0.1");
    await once(upstream, "listening");
    try {
      const reading = readNativeRecord(`http://127.0.0.1:${upstream.address().port}/records/item_1`, {
        signal: AbortSignal.timeout(2000), parse(value) { parsed++; return value; },
      });
      if (accepted) assert.deepEqual(await reading, record);
      else await assert.rejects(reading, { message: "Unsupported record response encoding" });
      if (bytes === null) await closed;
      assert.equal(parsed, accepted ? 1 : 0);
      assert.deepEqual(requests, [["GET", "identity"]]);
    } finally {
      upstream.closeAllConnections();
      await new Promise((resolve) => upstream.close(resolve));
    }
  });
});

for (const profile of ["defaults", "matched"]) for (const payload of ["catalog", "marketplace"]) {
  test(`native JSON transport: ${profile} ${payload}`, { timeout: 17000 }, async (t) => {
    const item = payload === "catalog"
      ? { id: "record_1", title: "Record", subtitle: "", description: "", fields: [], tags: [], related: [] }
      : record;
    const traceparent = "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01";
    const body = JSON.stringify(item);
    const reads = [];
    let mode = 200, primed, stalled;
    const upstream = createServer((req, res) => {
      reads.push({ method: req.method, path: req.url, socket: req.socket, traceparent: req.headers.traceparent });
      if (mode === 421 && req.socket !== primed) return res.end(body); // A hidden retry would succeed.
      if (mode === "drop") return req.socket.destroy();
      if (["partial", "partial-404", "split-404", "stall-body", "stall-404", "stall-503"].includes(mode)) {
        const status = mode.endsWith("-404") ? 404 : mode === "stall-503" ? 503 : 200;
        res.writeHead(status, { "Content-Type": "application/json", "Content-Length": Buffer.byteLength(body) + 1 });
        const socket = req.socket;
        if (mode === "stall-503") stalled(socket);
        res.write(body, () => {
          if (mode === "partial" || mode === "partial-404") socket.end();
          else if (mode === "split-404") stalled(socket, () => res.end(" "));
          else if (mode !== "stall-503") stalled(socket);
        });
        return;
      }
      if (mode === "stall-headers") return stalled(req.socket);
      res.writeHead(mode, { "Content-Type": "application/json", ...(mode === 302 ? { Location: "/retry" } : {}) });
      res.end(body);
    }).listen(0, "127.0.0.1");
    await once(upstream, "listening");
    try {
      await serving({ PROFILE: profile, HOSTS: "127.0.0.1", CATALOG_SOURCE: "api", MARKETPLACE_SOURCE: "api",
        API_BASE: `http://127.0.0.1:${upstream.address().port}` }, async (base) => {
        const url = `${base}/api/${payload}/${item.id}`;
        const headers = { traceparent };
        const get = () => fetch(url, { headers, signal: AbortSignal.timeout(2000) });
        const oneRead = (start, socket) => {
          assert.deepEqual(reads.slice(start).map((r) => [r.method, r.path, r.traceparent]),
            [["GET", `/${payload}/records/${item.id}`, payload === "marketplace" ? traceparent : undefined]]);
          if (socket) assert.ok(reads[start].socket === socket, "expected the primed upstream socket");
        };
        const first = await get();
        assert.equal(first.status, 200);
        assert.equal(first.headers.get("cache-control"), "no-store");
        assert.deepEqual(await first.json(), item);
        oneRead(0); primed = reads[0].socket;

        for (const [reply, expected] of [[421, 502], [404, 404], [503, 502], [302, 502], ["drop", 502], ["partial", 502], ["partial-404", 502]]) {
          mode = reply;
          const start = reads.length;
          const result = await get();
          await result.json();
          if (reply === 421) t.diagnostic(`primed 421: app status ${result.status}, upstream GETs ${reads.length - start}, first reused ${reads[start]?.socket === primed}`);
          assert.equal(result.status, expected, String(reply));
          assert.equal(result.headers.get("cache-control"), "no-store");
          oneRead(start, reply === 421 ? primed : null);
        }
        {
          mode = "split-404";
          const start = reads.length;
          const { promise: sent, resolve } = Promise.withResolvers();
          stalled = (socket, finish) => resolve({ socket, finish });
          const reading = get();
          const earlyResponse = reading.then(() => { throw new Error("404 returned before its final byte"); });
          const { socket, finish } = await Promise.race([sent, earlyResponse]);
          await Promise.race([delay(50), earlyResponse]);
          assert.equal(socket.destroyed, false, "404 upstream closed before its final byte");
          finish();
          const result = await reading;
          assert.equal(result.status, 404);
          await result.json();
          oneRead(start);
        }
        {
          mode = "stall-503";
          const start = reads.length;
          const { promise: closed, resolve } = Promise.withResolvers();
          stalled = (socket) => resolve(once(socket, "close", { signal: AbortSignal.timeout(2000) }));
          const [result] = await Promise.all([get(), closed]);
          assert.equal(result.status, 502);
          await result.json();
          oneRead(start);
        }

        for (mode of ["stall-headers", "stall-body", "stall-404"]) {
          const start = reads.length;
          const seen = new Promise((resolve) => { stalled = resolve; });
          const client = request(url, { headers, agent: false, signal: AbortSignal.timeout(2000) });
          client.on("error", () => {});
          client.end();
          try {
            const socket = await Promise.race([seen, once(client, "close").then(() => { throw new Error("App connection closed before the upstream read"); })]);
            const closed = once(socket, "close", { signal: AbortSignal.timeout(2000) });
            client.destroy();
            await closed;
            oneRead(start);
          } finally { client.destroy(); }
        }
        if (payload === "catalog") {
          mode = "stall-body";
          const start = reads.length;
          const { promise: seen, resolve } = Promise.withResolvers();
          stalled = (socket) => resolve(once(socket, "close", { signal: AbortSignal.timeout(13000) }));
          const [result] = await Promise.all([fetch(url, { headers, signal: AbortSignal.timeout(13000) }), seen]);
          assert.equal(result.status, profile === "matched" ? 503 : 504);
          assert.ok((await result.json()).error);
          oneRead(start);
        }
        mode = 200;
        const start = reads.length;
        const recovered = await get();
        assert.equal(recovered.status, 200);
        assert.deepEqual(await recovered.json(), item);
        oneRead(start);
      });
    } finally {
      upstream.closeAllConnections();
      await new Promise((resolve) => upstream.close(resolve));
    }
  });
}
