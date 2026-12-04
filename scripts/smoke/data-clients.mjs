import { base, engine, seen, check, driverStep, reportChecksAfter, withCleanup, withPage } from "./helpers.mjs";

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
      socket.onopen = () => socket.send("ACME");
      socket.onmessage = (e) => {
        resolve(e.data);
        socket.close();
      };
      socket.onerror = () => resolve("refused");
      setTimeout(() => resolve("no answer"), 4000);
    });
  const quotesUrl = `${base.replace(/^http/, "ws")}/quotes`;
  const quoted = String(await driverStep("data client: read its WebSocket quote", page.evaluate(talk, quotesUrl)));
  check("a WebSocket from the page's own origin is sent the stock it names", quoted.startsWith("{") && JSON.parse(quoted).id === "ACME", quoted);
  const name = "other-origin data client";
  const url = "http://other.test/";
  await reportChecksAfter((record) => withPage(browser, name, (elsewhere) => withCleanup(async () => {
    await driverStep(`${name}: install its route`, elsewhere.route(url,
      (route) => route.fulfill({ contentType: "text/html", body: "<title>Other</title>" })));
    await driverStep(`${name}: open the other origin`, elsewhere.goto(url, { timeout: 10_000 }), 10_000);
    const crossed = await driverStep(`${name}: read its WebSocket refusal`, elsewhere.evaluate(talk, quotesUrl));
    record("another site's page cannot open it", crossed === "refused", String(crossed));
  }, async () => {
    // CI's Firefox once stalled here (#317). Let go of the route before closing its
    // context, and name both steps so an unacknowledged close cannot look like a pass.
    seen(`[${engine}] (step) closing the other site's page`);
    await driverStep(`${name}: remove its routes`, elsewhere.unrouteAll({ behavior: "ignoreErrors" }));
  })));
}
