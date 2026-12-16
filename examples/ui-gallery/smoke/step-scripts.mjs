// Publish fixed names and categories only; browser error text can include fixture data.
const failureClasses = new Map([
  ["net::ERR_NETWORK_CHANGED", "network-changed"],
  ["net::ERR_ABORTED", "cancelled"],
  ["net::ERR_CONNECTION_RESET", "connection-reset"],
  ["net::ERR_CONNECTION_CLOSED", "connection-closed"],
  ["net::ERR_CONNECTION_REFUSED", "connection-refused"],
  ["net::ERR_TIMED_OUT", "timed-out"],
  ["net::ERR_BLOCKED_BY_CLIENT", "blocked"],
  ["net::ERR_BLOCKED_BY_RESPONSE", "blocked"],
]);

/** @param {{ on(event: "requestfailed", listener: (request: import("playwright").Request) => void): unknown;
 *   on(event: "response", listener: (response: import("playwright").Response) => void): unknown }} page
 * @param {string} base */
export function watchStepScripts(page, base) {
  const fixtureOrigin = new URL(base).origin;
  const script = (/** @type {string} */ url) => {
    const { origin, pathname } = new URL(url);
    if (origin !== fixtureOrigin) return;
    if (/^\/corten\/[^/]+\/corten\.js$/.test(pathname)) return "runtime";
    if (/^\/assets\/[^/]+\/scripts\/ui\.number_field\.js$/.test(pathname)) return "number field";
  };
  const status = new Map();
  const failed = new Map();
  page.on("requestfailed", request => {
    const name = script(request.url());
    if (name && !failed.has(name)) failed.set(name, failureClasses.get(request.failure()?.errorText ?? "") ?? "unclassified");
  });
  page.on("response", response => {
    const name = script(response.url());
    if (name) status.set(name, response.status());
  });
  return () => ({ status: [...status], failed: [...failed] });
}
