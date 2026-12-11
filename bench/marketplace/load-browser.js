import http from "k6/http";
import exec from "k6/execution";
import { Counter } from "k6/metrics";
import { check } from "k6";

// Separate opt-in producer. Match load.js except for the offer and the 200-only coding counters.
const target = __ENV.TARGET;
if (!["page", "json"].includes(target)) throw new Error("TARGET must be page or json");
const locales = ["en-US", "fr-FR", "de-DE"];
if (target === "page" ? __ENV.LOCALE !== "rotating" : __ENV.LOCALE !== undefined) throw new Error("pages require rotating locales; JSON has no locale");
const attempts = target === "page" ? locales.map((l) => new Counter("marketplace_locale_" + l.replace("-", "_"))) : [];
const codings = new Map(["identity", "gzip", "deflate", "br", "zstd", "unsupported"]
  .map((coding) => [coding, new Counter(`marketplace_coding_${coding}`)]));
const mode = __ENV.MODE;
if (!["fixed", "closed"].includes(mode)) throw new Error("MODE must be fixed or closed");
export const options = {
  discardResponseBodies: true,
  summaryTrendStats: ["avg", "p(50)", "p(95)", "p(99)", "max"],
  scenarios: { marketplace: mode === "fixed"
    ? { executor: "constant-arrival-rate", rate: Number(__ENV.RATE), timeUnit: "1s", duration: __ENV.DURATION, preAllocatedVUs: 200, maxVUs: 1000, gracefulStop: "10s" }
    : { executor: "constant-vus", vus: Number(__ENV.VUS), duration: __ENV.DURATION, gracefulStop: "10s" } },
};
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
    headers: { "Accept-Encoding": "gzip, deflate, br, zstd", Accept: target === "json" ? "application/json" : "text/html" },
    redirects: 0, timeout: "10s", tags: { name: target === "json" ? "/api/marketplace/:id" : "/marketplace/:id" },
  });
  // Record before the status check: even at cutoff, a checked 200 must
  // already have a coding sample. Neither observation decodes the body.
  if (response.status === 200) {
    const header = response.headers["Content-Encoding"];
    const coding = header === undefined ? "identity" : typeof header === "string" ? header.trim().toLowerCase() : "unsupported";
    (codings.get(coding) ?? codings.get("unsupported")).add(1);
  }
  check(response, { "marketplace status 200": (r) => r.status === 200,
    "marketplace content type": (r) => r.status !== 200 || (r.headers["Content-Type"] ?? "").includes(target === "json" ? "application/json" : "text/html") });
}
