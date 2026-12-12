# Native mixed production captures

`run.mjs` exports `async run(args)` and accepts an explicit, fresh local round (`wN`).
It executes the existing marketplace applications, not a shared renderer. It never runs a
cloud command, changes nightly state, publishes results, or edits an application. All nine
registry candidates and the retained measurement families remain in `summary.json`, including
when `--apps` selects a development subset. Missing images, missing responses, unsupported
forms, failed native operations and missing readback remain visible. They are not replacements
with easier requests.

## Run

### Read-only saved verification

The bounded [execution-evidence extension](PRODUCER-EVIDENCE.md#execution-lifecycle)
records and replays actual process limits and terminal OS cleanup observations.
Its additive `proof` requires mounted input snapshots, native response/probe replay,
tracked build inputs and actual terminal OS observations. It is not a readiness flag.

`verify.mjs` exports `async validateSaved({ folder, round, commit })`. `folder` is an
existing local saved round, `round` is its explicit `wN` identity, and `commit` is the
full lowercase 40-digit native **and harness** commit available in the local Git
repository. Different harness/build commits are not silently treated as equivalent.
Run the verifier from the measured checkout after collection:

```sh
node bench/mixed-production/verify.mjs --folder <saved-round-folder> --round w91 --commit <full-commit>
```

It prints one JSON `mixed-native-saved-verification/v1` verdict to stdout: `verified`
(exit 0), `failed` (exit 1), or `blocked` (exit 2). Invalid CLI arguments exit 1.
There is no write, fix, collect, execute, publish or ranking option. The API returns
the same object, including `issues` (`kind`, `code`, `at`), every candidate's raw
functional cells/outcomes/reasons and replayed oracle, and any replayed measurement
cells/aggregates. For new measured runs the verifier also reports `timingExcluded`
with the excluded adapters and their failure reasons, and `measurement.timedApps`
with the fully timed adapters. Incomplete or blocked proof and historical qualification
cannot authorize comparison. Functional findings do not prevent diagnostic timing, and diagnostic timings
do not establish parity or enter the comparable results.
Diagnostics do not include arbitrary saved values or exception messages. Invalid
round/commit arguments are not copied into the verdict; both identities remain null
until their bounded syntax has been validated.

Verification binds the current complete registry inventory, fixture, effective plan,
configuration, clean source/harness identity, every tracked build input, exact Git
archives and image build labels. It replays the unchanged mixed oracle from each
individual request artifact, compares source/merged captures and cells, and
rederives saved calibration/steady metrics with `deriveWindow`. Resource streams and
their original Docker rows/boundaries, participant identities, final sealed ledgers,
pass counts and complete-adapter aggregates are checked rather than accepting summary
`passed`/`eligible` flags. Unexecuted/failed cells remain visible and cannot rank.
Every local executable dependency imported for replay, including transitive catalog
statistics, fixtures, registry and conformance helpers, is checked against the requested
commit. A loader-based regression checks that validation reads cover the complete
imported dependency set, excluding the trusted verifier entry point itself.

The verifier reads only saved files and fixed local Git objects. Git replacement
refs are disabled, blob bytes are checked against their actual object IDs, lazy
fetch is disabled, every transport protocol is denied and prompting is disabled.
Inherited Git config/repository/trace environment overrides are discarded; missing
local objects fail instead of fetching or modifying the object store. It never resolves
saved external image/readback mapping paths, launches a browser,
executes saved settings, runs Docker or calls a network service. It rejects links
(including linked ancestors and hard-linked files), path escapes/ambiguous Windows
paths (including mixed-slash UNC/device forms before any filesystem access),
duplicate JSON keys/references and case-colliding filenames. It hashes the
whole folder before and after replay; stable saved artifacts are a prerequisite,
not permission to modify them concurrently. Limits are 100,000 entries, 1 GiB total,
256 MiB per file/Git command output, 32 MiB per JSON and depth 64; Git calls time out
after 60 seconds. Exceeding a bound fails closed. No saved artifact is written.

**Historical v1 limit:** original functional and measurement captures without the
additive producer evidence cannot receive a positive complete saved-proof verdict.
Their native response bytes are represented by
hashes/lengths, a redacted DOM and normalized rows, but v1 does not retain enough
credential-safe original response evidence to independently reconstruct and bind
all normalized page, JSON and state facts. The normalized unchanged oracle is still
replayed and reported, but that alone cannot set the verifier's `functionalPassed`
or the affected cell's `passed`. Missing proof is blocked; contradictory facts
(such as a normalized nonempty page from an empty response or executed image/state
differing from the bound build) are invalid. Functional executed-container image,
running state, exit/OOM state and start time are checked separately from build labels.
Missing executed-container proof stays blocked instead of inheriting image labels.

The original v1 `qualify-worker.mjs` saves sanitized hashes/capability cells,
not the original headers/page/form probes required by `validateProbes` and
`qualification`. Hashes cannot rederive production qualification. The host also
does not bind the original ID-keyed cgroup reader responses or inspected
`RestartCount` into the v1 window receipt. The additive producer extension now
replays those original ID-bound sidecars. Missing sidecars yield explicit blocked reasons even when all available
metrics replay. Known hash-only qualification shapes remain blocked, but malformed
probe containers, hashes or unrecognized capability keys are invalid, not an excuse
to downgrade contradictions to unsupported proof. Window HTTP response counts must
equal the actual positive-status stage receipts, including redirects and independent
state reads. Host elapsed time, when retained, must be finite, nonnegative and cover
the window; its absence is blocked proof. Functional-only runs remain non-performance evidence. A blocked
verdict is not a native parity, CPU or build-source success declaration.

The additive extension retains exact lock-integrity-checked tool archives and their
complete extracted file inventory, mounts them read-only beside the retained Git
archive, and binds actual inspected mount sources/modes. There is no dependency
download fallback. `MIXED_PRODUCTION_NPM_CACHE` can name an existing local npm cache.
Every archived file and every executable host input is checked against the commit;
a final host-input observation detects changes during collection.

Actual DOM query results replay the unchanged native snapshot; exact public JSON
response bytes replay record/state normalization. Native forms replay from the public
form descriptor and discovery receipt; the reader refuses a saved transport.
No expected markup is generated. Qualification replays the filtered actual probe journal through the
contract for its recorded profile. Historical `marketplace-production/v1` evidence
keeps its original meaning; the verifier still enforces the requested commit's
harness identity and does not translate old receipts into current qualifications.
Original cgroup stdout, participant restart counts,
all raw resource samples and the stats client's actual OS close event are required
for extended measurement proof. Unknown credential/filter shapes remain blocked.

`attemptComplete` and `dispositions` distinguish complete evidence from target success.
A fully recorded rejecting gate may have `verdict: "verified"`, issue kind
`target-failed`, and the appropriate `recorded-failed` / `gated-not-run` dispositions.
Only downstream stages that the replayed rejecting gate forbids are gated not-run.
Missing raw observations, interrupted captures and failed apparatus
are not waived. `functionalPassed` still means the original full inventory passed.
A comparison requires at least two timed adapters, all admitted adapters to finish
their measurement, and every original qualification, calibration, resource, ledger
and repeated-window check for those adapters, plus disjoint CPU placement. No failed
or unproved adapter is ranked. See
[producer evidence](PRODUCER-EVIDENCE.md) for the trust boundary and focused checks.

Present qualification slots must be either an artifact-backed outcome or the known
execution-failure variant; malformed slots are invalid, not `not-run`. Retained
hash-only probe facts must still obey exclusive response/failure variants and integer
body lengths. Window participants must have started before observation, and a retained
running state cannot have a nonzero exit code. Missing exit proof remains blocked.
Primary latency must fit its monotonic primary-start/finish span even when every saved
copy agrees. All retained HTTP step durations, including discovery, redirects and
readbacks, must fit the operation's real monotonic lifetime. Serial preparation work
must fit before primary start, and primary/redirect/readback work must fit after it;
these checks apply to warmup and measured cycles alike. Missing individual step
timestamps are not reconstructed from durations. Genuine unsent `dropped` rows retain
the unchanged oracle's failed outcome without requiring a primary receipt or becoming
invalid evidence.
Within each warmup or measured phase, complete cycles must be serial and each client's
requests must retain native plan order without overlapping. The two phases use separate
monotonic epochs. Retained qualification participants must agree with bound role/image,
running/exit/OOM state and resource/source configuration; missing participant proof is
blocked rather than supplied by a reported eligibility flag. Window slots are closed
variants: `not-run` and `failed` carry null metrics and no measurement artifact, while
measured/rejected outcomes require an artifact and matching metrics/statistics. Unknown
outcomes or artifact-less measured claims are invalid, not missing proof.
Derived qualification and its reconciled outcome are published together only after
the original probes, receipt and summary slot agree. A failed qualification gate
leaves null qualification and an invalid outcome, never a derived positive claim.

Run the complete saved-verifier regression suite independently of native collection:

```sh
node --test bench/mixed-production/verify.test.mjs
```

These tests use temporary saved files, coherent synthetic participant/window clocks,
and hostile mutations through the public API. They cover malformed qualification slots
and probe variants, participant lifetime/exit contradictions, physically impossible
latencies with matching dependent receipts/metrics, and recorded dropped outcomes.
They also cover changed replay executables, overlapping serial/client clocks,
qualification execution contradictions and malformed artifact-less window variants.
Qualification publication regressions cover all candidate/source gates, and HTTP
lifetime regressions cover each non-primary step, serial totals and warmup windows.
They are not native parity or performance measurements and do not remove v1 blockers.

Minimal collector/runner follow-up, outside this verifier repair: agree on a
credential-safe, replayable production-probe representation with the existing
qualification contract; retain original cgroup responses bound to participant IDs
at both boundaries, and full restart observations. Also retain credential-safe native
response/extraction evidence that independently binds normalized page/JSON/state
facts, without generating expected markup or trusting supplied success flags.
The preliminary producer sidecars are not consumed or
admitted by this v1 verifier; schema/acceptance extensions require separate review.
Do not persist session cookies
or CSRF values, manufacture missing observations, or relabel old v1 summaries as
fully verified.

Install the root tooling dependencies first (`npm ci`). Docker runs the browser in the pinned
Playwright image from the root manifest. Tool images are resolved/pulled and their IDs saved.

```sh
# Automatically build and check each selected native application without timing.
node bench/mixed-production/run.mjs w1 --build

# Reuse the existing cb-marketplace-<app> images, saving their resolved IDs/build labels.
node bench/mixed-production/run.mjs w2

# Build an immutable local native-port commit, without editing any application checkout.
node bench/mixed-production/run.mjs w4 --apps fastapi,django,spring --build --build-ref e8c23cf

# Check the selected inventory, then time each adapter that answered.
# Each timed adapter runs three equal-mix steady windows per source. No cloud action.
node bench/mixed-production/run.mjs w5 --build --measure --profile matched --passes 3 --duration 120 --warmup 15 --calibration 30

# Bounded diagnostic, not a deadline qualification or a throughput measurement.
node bench/mixed-production/run.mjs w3 --apps corten,express --build --request-timeout-ms 1200 --complete-delay-ms 30 --slow-delay-ms 2500 --cancel-after-ms 30 --cleanup-ms 150 --startup-timeout-ms 15000

node --test bench/mixed-production/*.test.mjs
```

The browser transport test also needs `MIXED_BROWSER_TESTS=1` and the matching installed
Chromium (or the matching Playwright container). It exercises real cookies, CSRF hidden fields,
opaque native actions, repeated fields, independent store reads and an actual HTTP abort. Its
small HTTP fixture is a transport test only, never native app parity evidence. Other hostile
tests deliberately construct invalid oracle inputs; those are not app captures either.

`--build` uses unique run-owned image tags, the current checkout and each app's existing build
context. Corten uses `bench/marketplace/corten/Dockerfile`; the others use
`bench/fullstack/apps/<app>/Dockerfile`, except that Mixed's Spring WebFlux deployment uses
its existing `Dockerfile.mixed`. Fresh `defaults` builds select WebFlux for Spring and Granian
ASGI for Django. They do not select the `matched` profile. Image reuse and explicit
`--build-ref` retain their existing deployment selection. These benchmark apps are outside
the Rust workspace and keep their existing specialized image builds. Build output, commit and dirty state are
saved. Build failures do not drop candidates. The runner removes its built image tags after
capture and never replaces the shared marketplace tags. Default/reused images may be stale:
their labels and IDs are evidence of what actually ran, not proof they match the checkout.

### Observe the runtime in retained images

After a standalone, untimed image-reuse round finishes, optionally record the installed
runtime versions:

```sh
node bench/mixed-production/observe-runtime.mjs w2
node bench/mixed-production/observe-runtime.mjs w2 --verify
```

The round must have a clean checkout and no cleanup failures. Use locally retained images
built at the same commit, for example the `cb-marketplace-<app>` images from a clean
standalone Marketplace build. This command does not accept a build or a measurement round.
It checks the saved image IDs and build labels, then runs a bounded version command on each
supported image by full ID, with no network, pull or app server. It uses one local Docker
socket for the whole capture, including cleanup. It never substitutes a
tag, a configured version or a different image when the recorded image is no longer present.
An unavailable probe is not a version result.

Keep the round directory stable until the command returns. It refuses a summary change
detected at its final reread or a missing positive probe-container removal acknowledgement.
It creates `results/w2/runtime-observations.json` without changing the summary or replacing
an existing receipt. The final reread and the receipt write are not one atomic operation.
`--verify` checks the receipt's fields and binding to the saved round and run ID without Docker.
This is installed-runtime evidence, not a toolchain or qualification receipt, and is not
read by the campaign or its saved-results verifier.

### Build input binding

Automatic builds archive the resolved commit and send the retained, hashed context bytes
to Docker on stdin. Ignored/untracked files and uncommitted app changes are never build
inputs. Without `--build-ref`, this commit is HEAD; commit native app changes before a
fresh diagnostic build. The harness's own dirty status is still recorded separately.

`--build-ref <7-to-40-digit-local-commit-hash>` requires `--build`. It archives that exact local
commit into the round's `build-source/`, builds its unchanged native Dockerfiles and records
the resolved commit, tree and archive hash separately from harness provenance. It never
checks out, cherry-picks or edits another lane's application files. No hidden image/source
filter, qualification declaration or oracle change is implied. All nine candidates remain in
the summary even for an explicit development `--apps` subset.

Additional value options: `--seed` (default 42), `--clients` (2), `--repetitions` (1), and the
timeouts shown above. Defaults reuse the legacy mixed driver's 40-second stalled upstream,
with a 60-second client timeout, 100-ms slow completion, 50-ms abort after upstream observation,
500-ms cleanup observation and 120-second startup limit. Short client deadlines cannot qualify
longer native server deadlines. Keep the client timeout and upstream delay beyond the native
deadline under test; the defaults exceed 30 seconds. All limits are bounded. Quotas are one
CPU/1 GiB per app, two CPUs/512 MiB per injector and two CPUs/1 GiB per capture worker;
apps/sources execute serially. These are
resource limits, not isolated CPU placement or calibrated load.

Optional `--images <json>` maps native app names to image references for diagnosis and cannot
be combined with `--build`. Optional `--readbacks <json>` maps app names to different existing
native readback paths. Neither option supplies successful evidence or bypasses a gate. The
automatic binding is `/api/alerts` for every candidate, including apps where it returns 404.
No configuration declares that a store exists or that an adapter passes.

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
a recursive Playwright value. Its saved JSON, credential filter, and replay checks are unchanged.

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

## Evidence And Gates

Results are atomically reserved under `results/<round>/`, never overwritten:

- `summary.json`: `mixed-native-run/v1`, complete inventory, every request cell, native image
  IDs/build provenance, host/tool settings, shared-contract/harness hashes, oracle verdicts,
  source container states, readiness probe status/body hashes, failures and cleanup outcomes.
  `functionalFindings` gives each failed cell's zero-based plan index, request ID, variant
  and reason. With `--measure`, `timingExcluded` names adapters that did not build, start
  or answer any functional request; `timing.timedApps` names those that finished timing.
- `plan.json`, `marketplace.json`: complete unchanged effective plan and numeric input fixture.
- `<app>/<source>/request_<n>.json`: durable primary-start marker, then actual normalized row,
  decoded native body hash/size, status/encoding/allowlisted headers, redacted native DOM,
  extraction, upstream events, state reads and individual oracle check. Cookies, hidden token
  values, action-query secrets and arbitrary exception/native error bodies are not persisted.
- `<app>/<source>/settings.json`, `capture.json` and `<app>-capture.json`: source settings,
  actual captures and merged `mixed-results/v1` oracle input. Interrupted workers retain saved
  attempts and explicit missing cells. Invalid attempted evidence remains invalid; it is not
  rewritten into an unsupported unsent row to get a valid oracle document.

The runner records the full Docker create ID and checks the participant before starting it
by ID. For functional setup failures, `summary.json` distinguishes create-command failure,
an unusable create ID, unconfirmed name or inspection evidence, and start-command failure
without retaining raw Docker errors. An acknowledged create is not a readiness result.

For a fresh Git archive, the extracted tree gets an empty `node_modules` directory so the
verified dependency snapshot can mount read-only at `/src/node_modules` under read-only
`/src`. The tar and its committed files are unchanged. Attached capture and qualification
workers start by their acknowledged IDs, not by names that could have been reused.

Cleanup skips roles that never attempted creation. After a failed start it removes only
the acknowledged container ID with matching ownership and checks that the container and
its recorded volumes are absent. A matching name alone is not authority; missing or
ambiguous ownership leaves a cleanup failure alongside the original setup failure.

`validateResults` runs on the real merged capture. Isolated cell checks use only that cell and
real preceding state transitions, with other cells explicitly unsupported, to expose independent
read results even when a different write lacks state evidence. A valid capture with the
wrong outcome now says what was expected and observed (for example, `expected deadline,
got completed`). Functional operation clocks are diagnostic wall times only.

Without `--measure`, the CLI leaves `readyForLoad: false`, `timingBlocked: true` and
`timing: null`, and exits nonzero on native parity, runner or cleanup failure. With
`--measure`, functional findings appear alongside each adapter's timing status. Exit is
zero only if every selected adapter completed timing and evidence retention and cleanup
succeeded, regardless of their functional findings.
`complete` at the top level means all original inventory capture loops finished,
not that the apps passed.

## Actual Mixed Load

`--measure` requires fresh automatic builds, clean committed source/harness state, and
at least two clients. It times every selected adapter that built, started and returned at least
one HTTP response in the functional capture. The default selection is the full inventory.
`--profile defaults|matched` explicitly selects the native
configuration variant: its Docker build argument, actual `PROFILE` environment, image ID and
runtime budgets are recorded. Matched uses the existing native production connection budget,
not a replacement server. Neither variant is assumed feature-qualified; failed defaults are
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
It still checks each new capture; saved replay independently validates the plan and records.
Oracle checks are outside individual primary HTTP latency observations, never a substitute for
real responses.

Defaults are three passes, a 15-second native warmup, a 30-second calibration and 120-second
steady admission window, with at most 64 complete cycles and 120 seconds to drain the last
cycle. The fixture-backed windows in r128 hit the former 16-cycle cap after 40 to 46 seconds
([#2381 Mixed Production r128 fixture windows exhaust 16 cycles before the two-minute target](https://github.com/corten-run/corten/issues/2381)).
`--passes`, `--duration`, `--warmup`, `--calibration`, `--tail-seconds` and `--max-cycles`
are explicitly bounded. A cycle budget exhausted before the window ends is a failure, not an
invented offered rate. All attempted operations and draining work remain in raw evidence.
The 64-cycle cap is an input change for future bindings, not a change to earlier runs.
After timing and participant cleanup, the runner can store larger timing JSON receipts as
gzip. A non-root Linux standalone run keeps plain receipts rather than modifying directories
owned by its containers. The logical paths, original bytes and receipt digests are unchanged.
The runner and verifier check the original 1 GiB and 100,000-entry limits on the stored tree;
packing saves bytes, not entries. The verifier accepts either plain or packed receipts (never
both at one path), with up to 32 MiB per decoded receipt and 4 GiB across the distinct packed
receipts. The runner also refuses a plain JSON receipt over 32 MiB under `measurement/` and
keeps its original bytes; other evidence retains its existing replay rules. These checks
still apply if a faster or differently configured run produces more cycles. If packing fails
or is interrupted, preserve the output as failed; do not edit it to qualify it. A pack or
storage limit failure is apparatus failure, not a measured outcome.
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

`measurement/` retains qualification, calibration, warmup, every raw request/cycle, window
clock, source/image/runtime identities, cgroup counters, Docker samples and failure cells.
Schemas are `mixed-native-measurement/v1`, `mixed-native-window/v1`,
`mixed-native-window-receipt/v1` and `mixed-native-metrics/v1`. Aggregates are measured pass
medians/ranges, not oracle rates. Useful throughput counts only completions accepted by the
oracle and is unavailable when a timed cycle cannot be validated. `readyForLoad` means at least one adapter
qualified and calibrated for both sources. `timingBlocked` means no adapter finished
every steady pass. A row with only a subset of its windows is not a timed adapter.

## Native Ports Needed

At the base `921cd8422d4293863981546ced30da5c2e256cf6`, the nine actions below calculate a
message and render it; none implements the required persistent session alert store/readback.
Real runner captures, not this source inspection, decide each saved failure cell. A route
mapping alone cannot fix these gaps. Implement the native store in each app, not in this runner:

| App | Native action to extend | Native readback/store work |
|---|---|---|
| Corten | `bench/marketplace/corten/src/main.rs:create_alert` | App-owned synchronized alert state, opaque session cookie, typed `/api/alerts` route. |
| ASP.NET | `bench/fullstack/apps/aspnet/Pages/Marketplace.cshtml.cs:Render` | Persist validated minor amounts in native session/store; JSON readback handler with same session. |
| Spring | `bench/fullstack/apps/spring/src/main/java/bench/itempage/MarketplaceController.java:show` | Session-backed accepted alerts and JSON `/api/alerts` controller; preserve CSRF and locale parsing. |
| Django | `bench/fullstack/apps/django/itempage/marketplace_views.py:show` | Native session-backed alerts plus JSON GET route and URL binding; preserve CSRF. |
| Express | `bench/fullstack/apps/express/server.mjs:marketplace` | Native session/store, accepted minor-unit persistence and JSON GET route; preserve origin rejection. |
| FastAPI | `bench/fullstack/apps/fastapi/app/main.py:marketplace` | Native session/store and JSON GET route; commit only after validated numeric input. |
| Topcoat | `bench/fullstack/apps/topcoat/src/marketplace_view.rs:marketplace_page` | Native session/store, POST persistence and registered JSON readback route. |
| Gin | `bench/fullstack/apps/gin/marketplace.go:routes` | Native session/store and GET handler; retain request context and same-origin write check. |
| Drogon | `bench/fullstack/apps/drogon/src/marketplace.cc:routes` | Native session/store plus GET handler; retain origin check and native async fetch lifecycle. |

For every port, missing records, invalid email/price and cross-site writes must not mutate
state; separate sessions must not share it. Independently test those invariants in the app.
Cancellation propagation and native deadlines also need app-local fixes wherever the injector
captures completion/pending work after client abort, or a response inconsistent with the
deadline contract. Do not change the oracle, relabel a timeout as a deadline, shorten native
timeouts only for a passing capture, or replace native work with runner-side behavior.

Local native diagnostics retained all 477 inventory cells. Cached-image round `w3` reached all
nine candidates; Spring needed the longer startup window in `w6`, and Django's two short-bound
preparation misses completed in `w8`. Every candidate's actual `/api/alerts` probes returned
404. Each completed candidate exercised 53 primary operations and 18 real POSTs, not a
readback declaration. These runs precede the separately owned Corten/ASP.NET/Express store
ports and do not certify those changes. Fresh Express `--build` round `w4` also exercised both
sources and removed its owned image tag.

The cancellation captures disconnected the upstream for Corten, Topcoat and Gin. ASP.NET,
Spring, Django, Express, FastAPI and Drogon still had pending upstream work at the cleanup
observation bound. Concrete native seams to extend are ASP.NET `MarketplaceSource.Get` and
its page callers (request cancellation token), Spring `MarketplaceSource.get` (blocking
client lifecycle), Django `MarketplaceSource.get` (blocking `requests` lifecycle), Express
`server.mjs:marketplace` (pass the native disconnect signal to `fetchMarketplaceRecord`),
FastAPI `main.py:marketplace` (disconnect-aware async fetch lifecycle), and Drogon
`marketplace.cc:get`/page route (use its native cancellable HTTP infrastructure rather than
the legacy callback fetch).

The short diagnostic deadline cells are client timeouts, not native deadline proof. Longer
Corten round `w7` observed three real native deadline responses: HTTP 500, with upstream
cancelled and no pending work. They still fail the existing deadline response contract.
`bench/marketplace/corten/src/source.rs:record` currently propagates the upstream timeout as
an ordinary error; native deadline status mapping needs an app-local fix, not a runner-side
reclassification. No capture authorizes load or supplies throughput evidence.

Immutable native-port builds subsequently exercised both sources from the original source
revisions recorded in their raw captures. The corresponding Python/Java and ASP.NET/Express
changes were imported here as `5858ddcc8` and `a50ef5283`; these import commits are not the
captures' measured identities. Each completed candidate passed 47/53
cells, including all 18 real accepted/rejected POSTs and their independent native store
reads. Their remaining cells were cancellation/deadline failures, not missing readback.
FastAPI returned 502 and Django 500 on native deadline; Spring, ASP.NET and Express still
reached the shorter diagnostic client deadline. The Corten build in that same native-port round exceeded
the bounded native build window and stayed image-unavailable, not unsupported. These are
functional observations of those exact commits, not production qualification or proof of
all storage invariants. Later native fixes must be rebuilt and rechecked.

Compiled-port round `w11`, whose native changes were imported as `f96868119`, observed Gin 50/53 and Drogon 47/53,
including all 18 native POST/readback cases per app. Gin cancelled upstream correctly but
returned 502 for all three native deadlines. Drogon left upstream work pending after abort
and returned 200 after all three 40-second deadline holds. Topcoat exceeded the bounded
build window and remained image-unavailable. No candidate was dropped or timed as qualified.
