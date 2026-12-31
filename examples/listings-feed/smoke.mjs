// Browser smoke test for the seller's page, against one instance with Postgres and NATS.
// Usage: node examples/listings-feed/smoke.mjs http://localhost:18485 (seller s1, the default seed)
import http from "node:http";
import { chromium } from "@playwright/test";
import { steady } from "../../scripts/lib/steady.mjs";
import { stall } from "../../scripts/lib/stall.mjs";
import { ready } from "../../scripts/lib/ready.mjs";

const base = process.argv[2];
if (!base) throw new Error("usage: node examples/listings-feed/smoke.mjs <base url>");
const seller = "s1";
const failures = [];
const seen = stall(5);
const check = (name, ok, detail = "") => {
  seen(name);
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? ` (${detail})` : ""}`);
  if (!ok) failures.push(name);
};
const committed = async () => Number(await (await fetch(`${base}/api/feeds/${seller}/seq`)).json());
/** The listings as the feed has them now, by id. */
const snapshot = async () => {
  const body = await (await fetch(`${base}/feeds/${seller}`, { headers: { accept: "application/json" } })).json();
  return { seq: body.seq, rows: new Map(body.rows.map((/** @type {any} */ r) => [r.id, r])) };
};
const usd = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" });

// The app listens only once it has migrated, seeded and started its cluster, and until then the page
// load would get nothing (#2140), so the smoke begins when the app says it is ready.
await ready(base);

const browser = steady(await chromium.launch());
/** What the page holds and what it asked for that did not arrive, printed when a wait times out. */
let report = async () => "";
try {
  const page = await (await browser.newContext()).newPage();
  const errors = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(e.message));
  /** @type {string[]} */
  const missed = [];
  page.on("requestfailed", (r) => missed.push(`${r.method()} ${r.url()}: ${r.failure()?.errorText}`));
  page.on("response", (r) => r.status() >= 400 && missed.push(`${r.request().method()} ${r.url()}: ${r.status()}`));
  // The feed's requests (the snapshot, each live stream), with how far each got: a stream that is
  // open and silent fails nothing.
  /** @type {Map<import("@playwright/test").Request, string>} */
  const feedRequests = new Map();
  const isFeed = (/** @type {import("@playwright/test").Request} */ r) => new URL(r.url()).pathname.startsWith("/feeds/");
  page.on("request", (r) => isFeed(r) && feedRequests.set(r, "sent"));
  page.on("response", (r) => feedRequests.has(r.request()) && feedRequests.set(r.request(), `answered ${r.status()}`));
  page.on("requestfinished", (r) => feedRequests.has(r) && feedRequests.set(r, `${feedRequests.get(r)}, finished`));
  page.on("requestfailed", (r) => feedRequests.has(r) && feedRequests.set(r, `${feedRequests.get(r)}, failed`));
  report = async () => {
    const shown = await outputs().catch((e) => `unreadable: ${e.message}`);
    return [
      `outputs: ${JSON.stringify(shown)}`,
      `console errors: ${errors.join(" | ") || "none"}`,
      `requests that failed: ${missed.join(" | ") || "none"}`,
      `feed requests: ${[...feedRequests].map(([r, state]) => `${r.url()}: ${state}`).join(" | ") || "none"}`,
    ].join("\n");
  };
  const outputs = () =>
    page.evaluate(() => Object.fromEntries([...document.querySelectorAll("output[name]")].map((o) => [o.getAttribute("name"), o.textContent ?? ""])));
  /** Each shown row's id with its price and market low cells. */
  const shownRows = () =>
    page.evaluate(() =>
      [...document.querySelectorAll("tbody tr")].map((tr) => ({
        id: tr.getAttribute("data-key") ?? "",
        price: tr.cells[4].textContent ?? "",
        market: tr.cells[5].textContent ?? "",
        above: tr.hasAttribute("data-above"),
      })),
    );
  /** Until the page has every change the database committed. */
  const caughtUp = async () => {
    const seq = await committed();
    await page.waitForFunction((s) => Number(document.querySelector('output[name="through"]')?.textContent) >= s, seq);
    return seq;
  };

  await page.goto(`${base}/sellers/${seller}`);
  await page.waitForFunction(() => document.querySelector('output[name="status"]')?.textContent === "live");
  const first = await outputs();
  const rows = await shownRows();
  check("the page draws the first 500 listings and counts the seller's", rows.length === 500 && first.listings === "5000", `${rows.length} rows, ${first.listings}`);
  check("the script follows the feed: one snapshot, live", first.snapshots === "1" && first.status === "live", JSON.stringify(first));

  // The rows are what the feed holds once the page has every change, written in the page's money.
  const matches = async () => {
    const { rows: feed } = await snapshot();
    const wrong = (await shownRows()).filter((r) => {
      const l = feed.get(r.id);
      return !l || r.price !== usd.format(l.price_cents / 100) || r.market !== usd.format(l.market_cents / 100) || r.above !== l.price_cents > l.market_cents;
    });
    return wrong.map((r) => r.id);
  };
  const before = await committed();
  const changesBefore = Number((await outputs()).changes);
  // The status line's live region is on the page before the answer, and the patch puts the line
  // inside it, so a screen reader reads it.
  const region = await page.$("[role=status]");
  await page.click("form button");
  await page.waitForFunction(() => (document.querySelector("[role=status]")?.textContent ?? "") !== "");
  const after = await caughtUp();
  check("the form's write commits once and its answer patches the status line", after === before + 1, `${before} -> ${after}`);
  const kept = await region?.evaluate((el) => el.isConnected && el === document.querySelector("[role=status]") && el.textContent !== "");
  check("the answer lands inside the live region that was there before it", kept === true, await page.evaluate(() => document.querySelector("[role=status]")?.outerHTML ?? "none"));
  const wrong = await matches();
  check("each shown row is redrawn from the change the feed brings", wrong.length === 0, wrong.length ? wrong.slice(0, 5).join(", ") : `${Number((await outputs()).changes) - changesBefore} change(s)`);

  // A change to listings the page does not draw is counted, not drawn, and leaves the shown rows as the feed has them.
  const drawnBefore = new Map((await shownRows()).map((r) => [r.id, r.market]));
  for (let i = 0; i < 5; i++) await fetch(`${base}/api/feeds/${seller}/market?n=100`, { method: "POST" });
  await caughtUp();
  const after100 = await matches();
  const moved = (await shownRows()).filter((r) => drawnBefore.get(r.id) !== r.market).length;
  check("500 more moves: the shown rows that moved are redrawn, the rest counted", after100.length === 0 && moved > 0 && (await shownRows()).length === 500, `${moved} redrawn${after100.length ? `, wrong: ${after100.slice(0, 5).join(", ")}` : ""}`);

  // A submit sent again with the same key (its answer lost) commits once.
  const resent = await page.evaluate(async () => {
    const form = /** @type {HTMLFormElement} */ (document.querySelector("form"));
    const body = new URLSearchParams(/** @type {any} */ (new FormData(form)));
    const send = () => fetch(form.action, { method: "POST", body, headers: { corten: "action" } }).then((r) => r.status);
    return [await send(), await send()];
  });
  const once = await committed();
  await caughtUp();
  check("a submit sent again with its key commits once", resent.every((s) => s < 300) && once === after + 5 + 1, `${resent} -> seq ${once}`);
  check("no console errors", errors.length === 0, errors.join(" | "));

  // A submit whose key a write to another feed already used (seller s2's: the JSON route commits
  // that write under the key, with nothing in it, since s2 has no listings) is refused, not
  // answered as that write's replay: a 422 that moves nothing, said in the same live region, and
  // the form gets a new key, so pressing again moves the lows.
  const used = crypto.randomUUID();
  const other = await fetch(`${base}/api/feeds/s2/market`, { method: "POST", headers: { "idempotency-key": used } });
  check("another feed's write takes the key first", other.ok, `${other.status} ${await other.text()}`);
  const keyField = "form input[data-submit]";
  await page.$eval(keyField, (el, key) => void (/** @type {HTMLInputElement} */ (el).value = key), used);
  const unmovedBefore = await committed();
  const errorsBefore = errors.length;
  const answered = page.waitForResponse((r) => r.request().method() === "POST" && new URL(r.url()).pathname === `/sellers/${seller}/market`);
  await page.click("form button");
  const refusal = await answered;
  // A refusal the page does not show fails the checks below, which say what it showed.
  await page.waitForFunction(
    ([field, key]) =>
      (document.querySelector("[role=status]")?.textContent ?? "").startsWith("Nothing moved") &&
      /** @type {HTMLInputElement | null} */ (document.querySelector(field))?.value !== key,
    [keyField, used],
    { timeout: 10_000 },
  ).catch(() => {});
  const unmoved = await committed();
  check("a key another feed's write used is a 422 that moves nothing", refusal.status() === 422 && unmoved === unmovedBefore, `${refusal.status()}, seq ${unmovedBefore} -> ${unmoved}`);
  const said = await region?.evaluate((el) => (el.isConnected && el === document.querySelector("[role=status]") ? el.textContent : null));
  check("the refusal is said inside the live region that was there before it", said?.includes("already used for another write") === true, String(said));
  const renewed = await page.$eval(keyField, (el) => /** @type {HTMLInputElement} */ (el).value);
  check("the refused form gets a new key", /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(renewed) && renewed !== used, renewed);
  await page.click("form button");
  await page.waitForFunction(() => (document.querySelector("[role=status]")?.textContent ?? "").startsWith("Market lows moved"));
  const movedAgain = await caughtUp();
  check("pressing again moves the lows with the new key", movedAgain === unmoved + 1, `${unmoved} -> ${movedAgain}`);
  // The browser reports the 422 it was answered; nothing else is an error.
  const unexpected = errors.slice(errorsBefore).filter((e) => !/status of 422/.test(e));
  check("no other console errors", unexpected.length === 0, unexpected.join(" | "));
  // Without JavaScript the form posts, and the page it lands on shows the write.
  const plain = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
  await plain.goto(`${base}/sellers/${seller}`);
  const posted = await committed();
  await plain.click("form button");
  await plain.waitForURL((u) => u.searchParams.has("after"));
  const landed = Number(new URL(plain.url()).searchParams.get("after"));
  check("without JavaScript the post lands on the page, asked for its write", landed === posted + 1, plain.url());
  // The page asks to be read again until its instance has the write; then it no longer asks.
  const settled = await plain.waitForFunction(() => !document.querySelector("noscript"), null, { timeout: 10_000 }).then(() => true, () => false);
  check("without JavaScript the page stops asking to be read again once it has the write", settled, plain.url());
  /** Each drawn row's id with its market low cell. */
  const drawn = await plain.evaluate(() =>
    [...document.querySelectorAll("tbody tr")].map((tr) => ({ id: tr.getAttribute("data-key") ?? "", market: tr.cells[5]?.textContent ?? "" })),
  );
  // Nothing else writes in this check, so the feed now is the feed at the write the page drew: a
  // later sequence would make a row look stale that the page drew correctly.
  const { rows: feed, seq } = await snapshot();
  const comparable = settled && seq === landed;
  check("without JavaScript no other write lands while the page is compared", seq === landed, `seq ${seq}, landed ${landed}`);
  if (comparable) {
    // A row the feed no longer has, or whose market low differs, is stale.
    const stale = drawn.filter((r) => {
      const l = feed.get(r.id);
      return !l || r.market !== usd.format(l.market_cents / 100);
    });
    check("without JavaScript the page it lands on has the write", drawn.length === 500 && stale.length === 0, `seq ${seq}, ${drawn.length} rows, ${stale.length} stale`);
  }

  // The sequence route the failover benchmark reads is unstaged: none of the app's stages (its middleware's
  // X-Instance among them) and its own caching, beside the page, which keeps them all.
  const polled = await fetch(`${base}/api/feeds/${seller}/seq`);
  const polledHeaders = Object.fromEntries(polled.headers);
  const polledBody = await polled.text();
  const pageRes = await fetch(`${base}/sellers/${seller}`);
  check(
    "the unstaged sequence meets no middleware and says its own caching, with nosniff and a sandbox",
    polled.ok && /^\d+$/.test(polledBody) && !("x-instance" in polledHeaders) && polledHeaders["cache-control"] === "private, no-store" &&
      polledHeaders["x-content-type-options"] === "nosniff" && polledHeaders["content-security-policy"] === "sandbox",
    `${polled.status} ${polledBody} ${JSON.stringify(polledHeaders)}`,
  );
  check("the page beside it keeps every stage", pageRes.headers.has("x-instance") && (pageRes.headers.get("content-security-policy") ?? "").includes("script-src"), JSON.stringify(Object.fromEntries(pageRes.headers)));
  // Its failure is the API's JSON, as every failure under /api is.
  const unknown = await fetch(`${base}/api/feeds/nobody/seq`);
  const problem = await unknown.json().catch(() => null);
  check("its failure is the API's Problem Details", unknown.status === 404 && unknown.headers.get("content-type") === "application/problem+json" && problem?.status === 404, `${unknown.status} ${unknown.headers.get("content-type")} ${JSON.stringify(problem)}`);
  // A name the app does not answer to (a DNS-rebound page's) is refused there as everywhere.
  const rebound = await new Promise((resolve, reject) => {
    const at = new URL(`${base}/api/feeds/${seller}/seq`);
    http.get({ hostname: at.hostname, port: at.port, path: at.pathname, headers: { host: "rebound.attacker.example" } }, (res) => {
      res.resume();
      resolve(res.statusCode);
    }).on("error", reject);
  });
  check("a request for another host name is refused (421)", rebound === 421, String(rebound));
  // Opened in a tab, its document is sandboxed: it runs on no origin of the app's.
  const tab = await (await browser.newContext()).newPage();
  await tab.goto(`${base}/api/feeds/${seller}/seq`);
  const opened = await tab.evaluate(() => ({ origin: self.origin, text: document.body.textContent?.trim() ?? "" }));
  await tab.goto(`${base}/sellers/${seller}`);
  const pageOrigin = await tab.evaluate(() => self.origin);
  check("opened in a tab it is a sandboxed document, on no origin of the app's", opened.origin === "null" && /^\d+$/.test(opened.text) && pageOrigin === new URL(base).origin, `${JSON.stringify(opened)}, page ${pageOrigin}`);
} catch (error) {
  console.log(`\n${await report()}`);
  throw error;
} finally {
  await browser.close();
}
if (failures.length) {
  console.log(`\n${failures.length} failed`);
  process.exit(1);
}
console.log("\nall passed");
process.exit(0);
