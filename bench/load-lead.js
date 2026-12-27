// The lead-in of a closed phase, for the k6 scripts and the Node readers (withoutLead in
// load-tool.mjs). Many servers accept one connection per event-loop turn, so when every user of a
// closed phase connects at once to a busy app, the last ones wait past k6's request timeout
// before the app has seen them. A lead-in scenario therefore opens each user's connection with
// one GET first, and the timed scenario starts after it on those connections.

// Below the 5 s for which Node and uvicorn keep an idle connection.
export const leadSeconds = 3;

// k6's own series of a closed phase, which the lead-in adds to. An empty threshold is what makes
// k6 export a series for one scenario.
export const timedSeries = ["http_reqs", "http_req_duration", "http_req_failed", "iterations", "iteration_duration", "dropped_iterations"];
export const seriesOf = (metric, scenario) => `${metric}{scenario:${scenario}}`;
export const timedThresholds = (scenario) => Object.fromEntries(timedSeries.map((metric) => [seriesOf(metric, scenario), []]));

export const connectScenario = (vus) => ({ executor: "per-vu-iterations", exec: "connect", vus, iterations: 1, maxDuration: `${leadSeconds}s`, gracefulStop: "0s" });

// Any answer opens the connection, so neither its status nor a refusal counts. A user the app has
// not accepted by the end of the lead-in connects in the timed scenario, where its wait counts.
export const openConnection = (http, base) => { http.get(`${base}/health/live`, { redirects: 0, timeout: `${leadSeconds}s` }); };
