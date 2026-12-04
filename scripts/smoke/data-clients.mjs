import http from "node:http";
import https from "node:https";
import { base, engine, seen, check, driverStep, deliverFixture, reportChecksAfter, watchRoute, withCleanup, withPage } from "./helpers.mjs";

// The browser reports an error but not the handshake's HTTP status. Check that at the app.
/** @param {URL} url @param {string} origin @returns {Promise<number | undefined>} */
const handshakeStatus = (url, origin) => new Promise((resolve, reject) => {
  const transport = url.protocol === "https:" ? https : http;
  const req = transport.request(url, {
    headers: {
      origin, connection: "Upgrade", upgrade: "websocket",
      "sec-websocket-version": "13", "sec-websocket-key": "dGhlIHNhbXBsZSBub25jZQ==",
    },
    signal: AbortSignal.timeout(4000),
  }, (response) => {
    response.destroy();
    resolve(response.statusCode);
  });
  req.on("upgrade", (response, socket) => {
    socket.destroy();
    resolve(response.statusCode);
  });
  req.on("error", reject);
  req.end();
});

export async function dataClients(page, browser) {
  // Without the page's cookie: the three stocks a first visit watches.
  const json = await driverStep("data client: read the JSON response", fetch(base, {
    headers: { accept: "application/json" }, signal: AbortSignal.timeout(5000),
  }).then((response) => response.json()));
  check("same URL as JSON for data clients", json.title === "Stocks | Watchlist" && json.data.stocks.length === 3, JSON.stringify(json.data.stocks.map((/** @type {{ id: string }} */ s) => s.id)));

  // A WebSocket (GET /quotes): the page's own origin opens it, names a stock and is sent its row.
  // Another site's page cannot, though the browser would send the user's cookies with its handshake.
  const talk = (/** @type {string} */ url) =>
    new Promise((resolve) => {
      const socket = new WebSocket(url);
      let opened = false;
      /** @param {string} outcome @param {string} [text] */
      const finish = (outcome, text) => {
        clearTimeout(timer);
        socket.onopen = socket.onmessage = socket.onerror = socket.onclose = null;
        if (socket.readyState < WebSocket.CLOSING) socket.close();
        resolve({ outcome, text });
      };
      const timer = setTimeout(() => finish("no answer"), 4000);
      socket.onopen = () => { opened = true; socket.send("ACME"); };
      socket.onmessage = (e) => finish("message", String(e.data));
      socket.onerror = () => finish(opened ? "failed after opening" : "error before opening");
      socket.onclose = () => finish(opened ? "closed after opening" : "closed before opening");
    });
  const quotesUrl = `${base.replace(/^http/, "ws")}/quotes`;
  const quote = await driverStep("data client: read its WebSocket quote", page.evaluate(talk, quotesUrl));
  const quoted = quote.text ?? "";
  check("a WebSocket from the page's own origin is sent the stock it names", quote.outcome === "message" && quoted.startsWith("{") && JSON.parse(quoted).id === "ACME", quoted || quote.outcome);
  const name = "other-origin data client";
  const url = "http://other.test/";
  await reportChecksAfter((record) => withPage(browser, name, async (elsewhere) => {
    let served = false;
    const fixture = watchRoute(elsewhere, name, url, async (route) => {
      await deliverFixture(`${name}: deliver the page`, route, { contentType: "text/html", body: "<title>Other</title>" });
      served = true;
    });
    await withCleanup(async () => {
      await fixture.install();
      await driverStep(`${name}: open the other origin`, elsewhere.goto(url, { timeout: 10_000 }), 10_000);
    }, fixture.remove);
    if (!served) throw new Error(`${name}: its route did not serve the page`);
    const fixturePage = await driverStep(`${name}: verify the fixture document`,
      elsewhere.evaluate(() => ({ origin: location.origin, title: document.title })));
    if (fixturePage.origin !== new URL(url).origin || fixturePage.title !== "Other") {
      throw new Error(`${name}: the fixture document was not loaded`);
    }
    const crossed = await driverStep(`${name}: observe its WebSocket handshake`, elsewhere.evaluate(talk, quotesUrl));
    const statusStep = `${name}: read the server handshake status`;
    const status = await driverStep(statusStep, handshakeStatus(new URL(`${base}/quotes`), fixturePage.origin).catch((cause) => {
      throw new Error(`${statusStep} failed`, { cause });
    }));
    record("another site's WebSocket gets an error without opening", crossed.outcome === "error before opening", crossed.outcome);
    record("the Watchlist server refuses an other-origin WebSocket handshake with HTTP 403", status === 403, String(status));
    // CI's Firefox once stalled while closing this page's context (#317).
    seen(`[${engine}] (step) closing the other site's page`);
  }));
}
