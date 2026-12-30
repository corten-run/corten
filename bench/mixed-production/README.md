# Mixed Production

Run the group with the [remote runner](../REMOTE.md):

```sh
node bench/remote.mjs --group mixed-production
```

The runner builds each app from the clean measured commit, checks its answers
with fixture and HTTP sources, then measures the adapters that answered.
It records every selected app, including missing cells and failed requests.
See [producer checks](PRODUCER-EVIDENCE.md) for what admits a comparison.
Publish the collected summary with
`node bench/results/publish.mjs mixed-production <remote-run-directory>`.

The default plan uses seed 42, two clients and one repetition. The stalled upstream
waits 40 seconds, with a 60-second client timeout, 100-ms slow completion,
50-ms abort after upstream observation, 500-ms cleanup observation and
120-second startup limit. Short client deadlines cannot qualify longer native
server deadlines.

## Native Contract

Django validates complete marketplace records and their requested IDs at the source
boundary: fixtures once at startup, API records on every fetch before JSON, page or
write handling. This does not replace functional qualification.

Every repetition uses the unchanged `bench/workloads/mixed.mjs` effective plan: 53 primary
operations, both sources, three page locales, numeric JSON, listing sorts/prefix filtering,
accepted/rejected localized writes, slow completion, server deadline and client cancellation.
Requests are serialized in plan order, satisfying the per-source/client ordering rule. A new
app container per source and a new browser/API cookie context per client isolate state.

The worker discovers the actual POST form and keeps native cookies, hidden/CSRF fields,
submitter fields, action query and encoding in memory. It sends the planned input through that
form's native HTTP transport, without disabling app protections. Redirects remain additional
visible work. JavaScript is off: this driver verifies the native no-JS HTTP path, not enhanced
browser behavior. It extracts the actual native HTML with the existing marketplace DOM
extractor. The document is fulfilled from the captured native response without another primary
fetch; native stylesheets can load, scripts cannot run. This parsing is not a CSP/security or
full marketplace browser qualification.
The driver sends the filtered DOM read receipt from Chromium as JSON text rather than as
a recursive Playwright value.

Independent readback is `GET /api/alerts`, HTTP 200 with `Content-Type: application/json`,
returning a bare, insertion-ordered array:

```json
[{"item_id":"item_1","email":"mixed-client@example.test","target_minor":125}]
```

Every object has exactly those three fields, with an integral positive USD minor amount.
The native application owns the store, locale parsing and validation. The runner never creates
an alert from expected inputs or from the confirmation message. Readback uses the same cookie
jar as discovery and POST. Three separate GETs capture `before`, `after`, and `readback`;
`readback.via = "independent-read"` describes the observed additional GET, not the POST echo.
The first state in each `(source, client)` is `[]`; accepted writes append exactly once and
rejected writes preserve it. No retries, resets, client-side sorting or state reconstruction.

The private authenticated injector records each actual upstream request, path, completion,
disconnect and pending work. Prep/state reads have separate operation IDs. Primary counters
include native redirect work, not preparation/readback. Cancellation explicitly aborts a real
HTTP request only after the upstream has observed the app's fetch. The injector never destroys
held work to manufacture a cancellation counter. A client abort with a still-running upstream
fails parity, even if cleanup later removes the app container.

The default Spring Mixed deployment ties its WebClient body read to the WebFlux
request subscription and maps its ten-second upstream deadline to HTTP 504.
Django's async Mixed view awaits HTTPX inside Django's ASGI request task, so a
disconnect cancels the read, and its whole-read deadline still returns HTTP 504
for a page. Topcoat's ten-second request layer drops the handler and its upstream
read and answers HTTP 503 in both Mixed profiles. The Mixed runner sets
`MIXED_PRODUCTION=1` for Topcoat; ordinary defaults keep no request layer. The default profile does not gain
Topcoat's matched-only headers. These changes do not replace the separate Spring
MVC or Django WSGI deployments used by other workloads.

## Actual Mixed Load

Measurement requires fresh automatic builds, clean committed source/harness state, and
at least two clients. It times every selected adapter that built, started and returned at least
one HTTP response in the functional capture. The default selection is the full inventory.
`--profile defaults|matched` explicitly selects the native
configuration variant: its Docker build argument, actual `PROFILE` environment, image ID and
runtime budgets are recorded. Matched uses the existing native production connection budget,
not a replacement server; Django's Granian 3 limits queued requests in its place
([Django production notes](../fullstack/apps/django/production.md#deployment)). Neither variant is assumed feature-qualified; failed defaults are
not relabeled as a passing variant. There is no external positive qualification input.

Every admitted adapter/source first runs the shared `bench/marketplace/qualify.mjs` precheck on
its real image/configuration. The `marketplace-production/v2` profile uses sequential,
completed HTTP requests for methods, errors, compression, security headers, CSRF/origin,
liveness, and API-source upstream error handling and recovery. It does not test request
size limits, held connections, or the upstream deadline. Original probes are validated
in memory. Saved capability cells and native probe/body hashes omit cookies and hidden
secrets. Qualification and calibration results are retained and affect comparison
eligibility, but do not stop steady timing. Warmup and steady cycles keep their
unchanged oracle results and actual upstream observations. A failed oracle or upstream
reconciliation leaves diagnostic metrics, not comparable metrics, when the window
otherwise has valid timing evidence. Missing or invalid timing, resource, or participant
evidence is not converted into a measurement. A shared apparatus or cleanup failure
can still prevent further work.

Connection-flood resistance: not measured.

Calibration and steady windows execute the shared plan, not k6's older item-page mix. Each
cycle has exactly the original source subplan (22 fixture or 31 API primary operations for the
default plan), all locales, listings, numeric JSON, accepted/rejected writes/readbacks and all
API slow variants. Clients run concurrently; each client's request order stays unchanged.
Every cycle uses fresh native cookie contexts, without a reset endpoint or reconstructed
state. Repeated source cycles are independent equal-plan cohorts. App/source containers are
fresh for each calibration or pass; the warmup runs on that same live app before its counters
and measured window begin.

The path-scoped injector observes actual native upstream work concurrently. It never forwards
benchmark IDs through an app. If a plan assigns two operations the same native record path,
the load phase refuses ambiguous attribution rather than changing the seed/plan or filling
expected counters. A prior pending read cannot be reassigned to another operation. Orphan
fetches, cached work, failed cancellation and any loaded semantic failure reject the window.
Every complete cycle is checked by the mixed oracle. The load worker validates and freezes its
own plan and records before warmup, then reuses the expected pages formatted on warmup cycles.
It still checks each new capture; the host checks the individual operations against the same plan.
Oracle checks are outside individual primary HTTP latency observations, never a substitute for
real responses.

Defaults are three passes, a 30-second native warmup (the same as Catalog, Marketplace and
JSON API), a 30-second calibration and 120-second steady admission window, with at most 64
complete cycles and 120 seconds to drain the last cycle. A cycle budget exhausted before the window ends is a failure, not an
invented offered rate.

Rates count actual complete-cycle operations over actual elapsed time including drain, so the
reported mix stays exact. Primary HTTP latency and full client journey latency are separate;
the latter includes native discovery, CSRF, readbacks, parsing and observation overhead.

The existing cgroup v2 reader supplies CPU before/after deltas for app, injector and generator;
the existing Docker stats sampler supplies timestamped CPU/memory samples. Missing or
backwards counters, stopped/restarted/OOM participants and missing memory samples fail closed.
Failed cleanup also blocks admission; a prior participant is never silently left running
while the next candidate is timed.
The shared sampler timestamps receipt, not the daemon's sampling clock. Buffered samples can
share a timestamp; the metrics preserve and count collisions, require an observed clock span
and reject backwards clocks rather than inventing sample spacing.
Generator and upstream CPU must stay below 70% of their quotas, with generator event-loop
p99 delay at most 20 ms. A steady window needs three complete equal-mix cycles and at most
25% drain. These declared calibration checks expose generator/upstream limitations; they do
not prove saturation or turn observed throughput into capacity.

`MIXED_PRODUCTION_APP_CPUS`, `MIXED_PRODUCTION_LOAD_CPUS` and
`MIXED_PRODUCTION_API_CPUS` reuse existing disjoint CPU-set validation (quotas 1/4/2). Without
explicit placement, observations stay diagnostic and `comparisonEligible` stays false.
CPU-headroom denominators honor the smaller of quota and explicit CPU-set width, never the
nominal quota alone when placement is narrower.
Comparison eligibility still requires the full cohort, three or more complete passes and
every observed gate, with no evidence gaps. Subset timings are diagnostic.
Explicit placement still does not establish an otherwise quiet or dedicated host. Do not
publish comparative throughput claims from a concurrently loaded workstation.

Aggregates are measured pass medians/ranges, not oracle rates.
Useful throughput counts only completions accepted by the
oracle and is unavailable when a timed cycle cannot be validated. `readyForLoad` means at least one adapter
qualified and calibrated for both sources. `timingBlocked` means no adapter finished
every steady pass. A row with only a subset of its windows is not a timed adapter.
