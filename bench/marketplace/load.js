import http from "k6/http";
import exec from "k6/execution";
import { Counter } from "k6/metrics";
import { check } from "k6";
const target = __ENV.TARGET;
if (!["page", "json"].includes(target)) throw new Error("TARGET must be page or json");
const locales = ["en-US", "fr-FR", "de-DE"];
if (target === "page" ? __ENV.LOCALE !== "rotating" : __ENV.LOCALE !== undefined) throw new Error("pages require rotating locales; JSON has no locale");
const attempts = target === "page" ? locales.map((l) => new Counter("marketplace_locale_" + l.replace("-", "_"))) : [];
const mode = __ENV.MODE;
if (!["fixed", "closed"].includes(mode)) throw new Error("MODE must be fixed or closed");
const acceptEncoding = __ENV.ACCEPT_ENCODING;
if (!acceptEncoding) throw new Error("ACCEPT_ENCODING is required");
export const options = {
  discardResponseBodies: true,
  summaryTrendStats: ["avg", "p(50)", "p(95)", "p(99)", "max"],
  // No thresholds: what the app fails to serve is read and recorded by run-contract.mjs
  // (readOutcome), so k6 exits 0 and the later phases still run (#1128).
  scenarios: { marketplace: mode === "fixed"
    ? { executor: "constant-arrival-rate", rate: Number(__ENV.RATE), timeUnit: "1s", duration: __ENV.DURATION, preAllocatedVUs: 200, maxVUs: 1000, gracefulStop: "10s" }
    : { executor: "constant-vus", vus: Number(__ENV.VUS), duration: __ENV.DURATION, gracefulStop: "10s" } },
};
// Every answer but a 200 is a failed request (k6 would count a 3xx as served).
http.setResponseCallback(http.expectedStatuses(200));
export function handleSummary(data) {
  return { "/tmp/marketplace-clock.json": JSON.stringify({ testRunDurationMs: data.state.testRunDurationMs }) };
}
export default function () {
  const id = 1 + Math.floor(500 * Math.pow(Math.random(), 2));
  const slot = target === "page" ? exec.scenario.iterationInTest % locales.length : null;
  const path = slot === null ? "/api/marketplace/item_" : `/marketplace/${locales[slot]}/item_`;
  if (slot !== null) attempts[slot].add(1);
  const response = http.get(`${__ENV.BASE}${path}${id}`, {
    headers: { "Accept-Encoding": acceptEncoding, Accept: target === "json" ? "application/json" : "text/html" },
    redirects: 0, timeout: "10s", tags: { name: target === "json" ? "/api/marketplace/:id" : "/marketplace/:id" },
  });
  check(response, { "marketplace status 200": (r) => r.status === 200,
    // Asked of a 200 only, so its failures are served answers of the wrong kind, a parity failure.
    "marketplace content type": (r) => r.status !== 200 || (r.headers["Content-Type"] ?? "").includes(target === "json" ? "application/json" : "text/html") });
}
