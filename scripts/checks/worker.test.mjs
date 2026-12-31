// @ts-check
// The service worker `corten::pwa` generates, run with the browser's service worker globals
// stubbed: which requests it answers from its cache and which it leaves to the network (#1133),
// that a navigation it answers is sent once, a network-only one included (#1524), and that the
// offline page it keeps is one asked for with nobody's credentials.
// The worker is a template in pwa.rs that `Pwa::worker_js` fills in; this reads it from there.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const START = 'const WORKER_TEMPLATE: &str = r#"';
const source = readFileSync(new URL("../../crates/corten/src/pwa.rs", import.meta.url), "utf8");
const from = source.indexOf(START);
const to = source.indexOf('\n"#;', from);
const template = from >= 0 && to > from ? source.slice(from + START.length, to) : "";

/** The worker as `worker_js` fills it, for an app whose versioned files are under `/assets/`, with
 * a network-only prefix of its own and one inside the cached `/assets/`. */
const worker = template
  .replace("__IMPORTS__", "")
  .replace("__CACHE__", '"corten-v1"')
  .replace("__OFFLINE__", '"/offline"')
  .replace("__PRECACHE__", '["/corten/v1/corten.js"]')
  .replace("__NETWORK_ONLY__", '["/api/", "/assets/private/"]')
  .replace("__CACHED__", '["/assets/", "/corten/"]');

/**
 * Runs the worker and returns a function that sends it a fetch event and says what it did: whether
 * it answered (`respondWith`), its answer, and the requests it fetched and read from its cache.
 * `preload` is false for a browser without navigation preload.
 */
function load({ preload = true } = {}) {
  /** @type {Record<string, Function[]>} */
  const listeners = {};
  /** @type {any[]} */
  const fetched = [];
  /** @type {any[]} */
  const read = [];
  const self = {
    location: { origin: "https://shop.example" },
    registration: preload ? { navigationPreload: { enable: async () => {} } } : {},
    addEventListener: (/** @type {string} */ type, /** @type {Function} */ listener) => (listeners[type] ??= []).push(listener),
  };
  const context = {
    self,
    URL,
    Response,
    caches: {
      match: async (/** @type {any} */ request) => {
        read.push(request);
        return request === "/offline" ? new Response("offline page") : undefined;
      },
      open: async () => ({ put: async () => {} }),
    },
    fetch: async (/** @type {any} */ request) => {
      fetched.push(request);
      return new Response("bytes", { headers: { "cache-control": "public, max-age=31536000, immutable" } });
    },
  };
  vm.runInNewContext(worker, context);
  /**
   * What the worker does with a request: `preloadResponse` is what navigation preload gives it
   * (undefined when none was sent).
   * @param {{url: string, method?: string, destination?: string, headers?: Record<string, string>, mode?: string, preloadResponse?: Promise<Response | undefined>}} init
   */
  const send = (init) => {
    const request = {
      method: init.method ?? "GET",
      mode: init.mode ?? "no-cors",
      url: `https://shop.example${init.url}`,
      destination: init.destination ?? "",
      headers: new Headers(init.headers ?? {}),
    };
    /** @type {Promise<Response> | undefined} */
    let answer;
    const preloadResponse = init.preloadResponse ?? Promise.resolve(undefined);
    const event = { request, respondWith: (/** @type {Promise<Response>} */ r) => (answer = r), waitUntil: () => {}, preloadResponse };
    for (const listener of listeners.fetch ?? []) listener(event);
    return { answered: answer !== undefined, answer, fetched, read };
  };
  /** Whether the worker answers `request` itself (`respondWith`) rather than leaving it. */
  const answers = (/** @type {Parameters<typeof send>[0]} */ init) => send(init).answered;
  return Object.assign(answers, { send });
}

test("the worker template is found in pwa.rs and every placeholder is filled", () => {
  assert.ok(template.includes('self.addEventListener("fetch"'), "WORKER_TEMPLATE moved or changed shape in pwa.rs");
  assert.doesNotMatch(worker, /__[A-Z_]+__/);
});

test("a versioned file is answered from the worker's cache", () => {
  const answers = load();
  assert.equal(answers({ url: "/assets/abc123/app.css", destination: "style" }), true);
  assert.equal(answers({ url: "/assets/abc123/grading/condition.vtt", destination: "track" }), true, "a caption file is cached like any versioned file");
  assert.equal(answers({ url: "/assets/abc123/grading/poster.jpg", destination: "image" }), true, "a poster is cached like any versioned file");
});

test("a range, or the video or audio a player loads, is left to the network", () => {
  const answers = load();
  assert.equal(answers({ url: "/assets/abc123/grading/condition.mp4", headers: { range: "bytes=100-199" } }), false, "the cache cannot hold a 206");
  assert.equal(answers({ url: "/assets/abc123/grading/condition.mp4", destination: "video" }), false, "storing it would download the whole video");
  assert.equal(answers({ url: "/assets/abc123/sound.m4a", destination: "audio" }), false);
});

test("a versioned request with If-Match is left to the network", () => {
  const answers = load();
  const url = "/assets/abc123/app.css";
  assert.equal(answers({ url }), true);
  assert.equal(answers({ url, headers: { "if-match": '"earlier-file"' } }), false);
});

test("other requests are not touched", () => {
  const answers = load();
  assert.equal(answers({ url: "/api/items" }), false, "a network-only prefix");
  assert.equal(answers({ url: "/items/1" }), false, "not a versioned file");
});

test("a request under a network-only prefix inside a cached one is left to the network", () => {
  const answers = load();
  assert.equal(answers({ url: "/assets/private/report.css", destination: "style" }), false, "network-only wins over cached");
  assert.equal(answers({ url: "/assets/abc123/app.css", destination: "style" }), true, "the rest of the cached prefix is still cached");
});

test("a network-only navigation is the answer to the request navigation preload sent, and nothing else", async () => {
  const { send } = load();
  const sent = send({ url: "/api/callback?code=1", mode: "navigate", preloadResponse: Promise.resolve(new Response("signed in")) });
  assert.equal(sent.answered, true, "declined, the browser would drop the preload's answer and send it again");
  assert.equal(await (await sent.answer)?.text(), "signed in");
  assert.deepEqual([sent.fetched.length, sent.read.length], [0, 0], "no second request, and no cache");
});

test("a network-only navigation no preload was sent for is fetched once", async () => {
  const { send } = load();
  const sent = send({ url: "/api/callback?code=1", mode: "navigate" });
  assert.equal(await (await sent.answer)?.text(), "bytes");
  assert.deepEqual([sent.fetched.length, sent.read.length], [1, 0]);
});

test("a network-only navigation fails when the network does: no offline page, no second try", async () => {
  const { send } = load();
  const sent = send({ url: "/api/callback?code=1", mode: "navigate", preloadResponse: Promise.reject(new TypeError("offline")) });
  await assert.rejects(/** @type {Promise<Response>} */ (sent.answer), TypeError);
  assert.deepEqual([sent.fetched.length, sent.read.length], [0, 0]);
});

test("any other navigation still falls back to the offline page", async () => {
  const { send } = load();
  const sent = send({ url: "/items/1", mode: "navigate", preloadResponse: Promise.reject(new TypeError("offline")) });
  assert.equal(await (await sent.answer)?.text(), "offline page");
  const preloaded = send({ url: "/items/1", mode: "navigate", preloadResponse: Promise.resolve(new Response("item")) });
  assert.equal(await (await preloaded.answer)?.text(), "item");
  assert.equal(preloaded.fetched.length, 0, "the preload's answer is the page");
});

test("without navigation preload, or for a posted form, a network-only navigation is left to the browser", () => {
  assert.equal(load({ preload: false })({ url: "/api/callback?code=1", mode: "navigate" }), false, "declining sends it once");
  assert.equal(load()({ url: "/api/session", mode: "navigate", method: "POST" }), false, "navigation preload is for GET alone");
  assert.equal(load()({ url: "/items/1", mode: "navigate", method: "POST" }), false);
});

/**
 * Installs and activates the worker in a browser whose caches hold `kept` (a cache's name to its
 * paths and their answers), with a server that answers the offline page with `offline`, which
 * throws where the browser gets no answer. Says what the caches hold afterwards, how the page was
 * asked for, and whether the install took.
 * @param {{ offline: (request: { method: string, credentials: string }) => Response, kept?: Record<string, Record<string, string>> }} init
 */
async function install({ offline, kept = {} }) {
  /** @type {Map<string, Map<string, Response>>} */
  const stores = new Map(
    Object.entries(kept).map(([name, pages]) => [name, new Map(Object.entries(pages).map(([url, body]) => [url, new Response(body)]))]),
  );
  /** @type {Record<string, (event: { waitUntil: (work: Promise<unknown>) => void }) => void>} */
  const listeners = {};
  /** @type {{ url: string, method: string, credentials: string, cache: string, redirect: string }[]} */
  const asked = [];
  /** What the browser does with a request: a redirect is an error, followed or handed back. */
  const fetch = async (/** @type {string | Request} */ request, /** @type {RequestInit} */ init = {}) => {
    const { url, method = "GET", credentials = "same-origin", cache = "default", redirect = "follow" } =
      typeof request === "string" ? { url: request, ...init } : request;
    const path = new URL(url, "https://shop.example").pathname;
    asked.push({ url: path, method, credentials, cache, redirect });
    const answer = path === "/offline" ? offline({ method, credentials }) : new Response("a script");
    if (answer.status < 300 || answer.status > 399) return answer;
    if (redirect === "manual") return Response.error(); // as an opaque redirect: status 0, not ok
    throw new TypeError("a sign-in page on another site sends no CORS headers");
  };
  const open = async (/** @type {string} */ name) => {
    const store = stores.get(name) ?? new Map();
    stores.set(name, store);
    const put = async (/** @type {string} */ url, /** @type {Response} */ answer) => void store.set(url, answer);
    return {
      put,
      addAll: async (/** @type {string[]} */ urls) => {
        const answers = await Promise.all(urls.map((url) => fetch(url)));
        if (answers.some((answer) => !answer.ok)) throw new TypeError("addAll takes only answers that are ok");
        await Promise.all(urls.map((url, i) => put(url, answers[i])));
      },
    };
  };
  const self = {
    location: { origin: "https://shop.example" },
    registration: {},
    clients: { claim: async () => {} },
    skipWaiting: async () => {},
    addEventListener: (/** @type {string} */ type, /** @type {any} */ listener) => (listeners[type] = listener),
  };
  const caches = { open, keys: async () => [...stores.keys()], delete: async (/** @type {string} */ name) => stores.delete(name) };
  vm.runInNewContext(worker, { self, URL, Response, Request, caches, fetch, console: { warn: () => {} } });
  /** Dispatches `type` and waits for what the worker asked the browser to wait for. */
  const dispatch = async (/** @type {string} */ type) => {
    /** @type {Promise<unknown>[]} */
    const work = [];
    listeners[type]({ waitUntil: (promise) => work.push(promise) });
    await Promise.all(work);
  };
  const installed = await dispatch("install").then(() => dispatch("activate")).then(() => true, () => false);
  /** @type {Record<string, string>} */
  const pages = {};
  for (const store of stores.values()) {
    const page = store.get("/offline");
    if (page) pages.offline = `${pages.offline ?? ""}${await page.text()}`;
  }
  const scripts = [...stores.values()].some((store) => store.has("/corten/v1/corten.js"));
  const holds = [...(stores.get("corten-v1")?.keys() ?? [])];
  return { installed, page: pages.offline, scripts, holds, caches: [...stores.keys()], asked: asked.filter(({ url }) => url === "/offline") };
}

/**
 * How the page is asked for as nobody, and the question after no answer: is the server there? A
 * redirect is handed back, not followed: to a sign-in page of the same site it would be kept as the
 * offline page, and to another site's it would look like no answer.
 */
const AS_NOBODY = { url: "/offline", method: "GET", credentials: "omit", cache: "reload", redirect: "manual" };
const REACHED = { url: "/offline", method: "HEAD", credentials: "same-origin", cache: "no-store", redirect: "manual" };

test("the offline page is asked for with no credentials, and not taken from the browser's own cache", async () => {
  const { installed, page, scripts, asked } = await install({ offline: () => new Response("nobody's page") });
  assert.deepEqual([installed, page, scripts], [true, "nobody's page", true]);
  // `omit` leaves out cookies and HTTP credentials; the HTTP cache may hold a copy a visitor opened.
  assert.deepEqual(asked, [AS_NOBODY]);
});

// Held by every worker so far: what makes the last release's cache an older one is its name, which
// `the_cache_is_not_the_one_an_earlier_release_kept_the_offline_page_in` in pwa.rs pins.
test("a new worker deletes the caches of older ones, and leaves the app's own", async () => {
  const kept = { "corten-v0": { "/offline": "Ann's page" }, "the-app-s-own": { "/x": "x" } };
  const { page, caches } = await install({ offline: () => new Response("nobody's page"), kept });
  assert.equal(page, "nobody's page");
  assert.deepEqual(caches, ["the-app-s-own", "corten-v1"]);
});

test("a server that wants credentials for the offline page leaves the worker without one, installed", async () => {
  const redirect = () => new Response(null, { status: 302, headers: { location: "https://login.example/" } });
  for (const offline of [redirect, () => new Response("sign in", { status: 401 }), () => new Response("no", { status: 403 })]) {
    const { installed, page, scripts } = await install({ offline, kept: { "corten-v0": { "/offline": "Ann's page" } } });
    assert.deepEqual([installed, page, scripts], [true, undefined, true], `${offline().status}`);
  }
});

test("a server that takes no connection without a client certificate leaves the worker without a page, installed", async () => {
  // As in Firefox, where `omit` offers no certificate, so the connection ends; the visitor's own
  // requests have one. (Chromium offers it here too, and gets the page.)
  const offline = (/** @type {{ credentials: string }} */ { credentials }) => {
    if (credentials === "omit") throw new TypeError("Failed to fetch");
    return new Response("Ann's page");
  };
  const { installed, holds, asked } = await install({ offline });
  assert.deepEqual([installed, holds], [true, ["/corten/v1/corten.js"]], "nothing of the visitor's answer is kept");
  assert.deepEqual(asked, [AS_NOBODY, REACHED, AS_NOBODY]);
});

test("with no network the install stops, though the files it caches are at hand", async () => {
  // As where the browser's HTTP cache has the scripts: they are answered, the offline page is not.
  const offline = () => {
    throw new TypeError("Failed to fetch");
  };
  const { installed, caches, asked } = await install({ offline, kept: { "corten-v0": {} } });
  assert.equal(installed, false);
  assert.ok(caches.includes("corten-v0"), "the worker before it keeps what it has");
  assert.deepEqual(asked, [AS_NOBODY, REACHED]);
});

test("a connection that dropped once costs no offline page", async () => {
  let dropped = false;
  const offline = (/** @type {{ credentials: string }} */ { credentials }) => {
    if (!dropped) {
      dropped = true;
      throw new TypeError("Failed to fetch");
    }
    return new Response(credentials === "omit" ? "nobody's page" : "Ann's page");
  };
  const { installed, page } = await install({ offline });
  assert.deepEqual([installed, page], [true, "nobody's page"]);
});

// Held before the page was asked for apart from the files (`addAll` takes only what is ok): asking
// for it by itself must not lose it.
test("a server that fails, or asks to be asked later, stops the install, so the browser tries again", async () => {
  for (const status of [429, 500, 503]) {
    const { installed, caches } = await install({ offline: () => new Response("busy", { status }), kept: { "corten-v0": {} } });
    assert.equal(installed, false, `${status}`);
    assert.ok(caches.includes("corten-v0"), "the worker before it keeps what it has");
  }
});
