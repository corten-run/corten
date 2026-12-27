import http from "k6/http";
import { check } from "k6";
import { Counter } from "k6/metrics";
import { failureClass, failureClasses, requestOutcome } from "./load-outcome.js";
import { connectScenario, leadSeconds, openConnection, seriesOf, timedThresholds } from "../load-lead.js";
const observed = __ENV.CATALOG_TIMED_EVIDENCE === "1";
const counters = observed ? Object.fromEntries(["successes", "timeouts", "http_errors", "invalid_responses"].map((name) => [name, new Counter(`catalog_${name}`)])) : null;
// Only a failure adds to one of these, so a run without failures never emits them.
const failures = observed ? Object.fromEntries(failureClasses.map((name) => [name, new Counter(`catalog_failed_${name}`)])) : null;
let countersInitialized = false;
const target = __ENV.TARGET;
if (!["page", "json"].includes(target)) throw new Error("TARGET must be page or json");
const mode = __ENV.MODE;
if (!["fixed", "closed"].includes(mode)) throw new Error("MODE must be fixed or closed");
const vus = Number(__ENV.VUS);
const timed = (metric) => mode === "fixed" ? metric : seriesOf(metric, "catalog");
export const options = {
  discardResponseBodies: true,
  summaryTrendStats: ["avg", "p(50)", "p(95)", "p(99)", "max"],
  thresholds: { ...(mode === "fixed" ? {} : timedThresholds("catalog")),
    [timed("http_req_failed")]: ["rate==0"], checks: ["rate==1"], [timed("dropped_iterations")]: ["count==0"] },
  scenarios: mode === "fixed"
    ? { catalog: { executor: "constant-arrival-rate", rate: Number(__ENV.RATE), timeUnit: "1s", duration: __ENV.DURATION, preAllocatedVUs: 200, maxVUs: 1000, gracefulStop: "10s" } }
    : { connect: connectScenario(vus),
      catalog: { executor: "constant-vus", vus, duration: __ENV.DURATION, startTime: `${leadSeconds}s`, gracefulStop: "10s" } },
};
export function connect() { openConnection(http, __ENV.BASE); }
export default function () {
  const id = 1 + Math.floor(500 * Math.pow(Math.random(), 2));
  const path = target === "json" ? "/api/catalog/record_" : "/catalog/record_";
  const response = http.get(`${__ENV.BASE}${path}${id}`, {
    headers: { "Accept-Encoding": "identity", Accept: target === "json" ? "application/json" : "text/html" },
    redirects: 0, timeout: "10s", tags: { name: target === "json" ? "/api/catalog/:id" : "/catalog/:id" },
  });
  check(response, { "catalog status 200": (r) => r.status === 200,
    "catalog content type": (r) => (r.headers["Content-Type"] ?? "").includes(target === "json" ? "application/json" : "text/html") });
  if (counters) {
    if (!countersInitialized) {
      for (const counter of Object.values(counters)) counter.add(0);
      countersInitialized = true;
    }
    const outcome = requestOutcome(response, target);
    counters[outcome].add(1);
    if (outcome === "http_errors" || outcome === "invalid_responses") failures[failureClass(response)].add(1);
  }
}
