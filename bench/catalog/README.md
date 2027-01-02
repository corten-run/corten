# Catalog benchmark

A locale-neutral record-detail page, separate from the marketplace workload in
`../fullstack`. No currency, dates, counts, plural messages or localized numbers. The data is
strings only, and every app escapes those strings using its framework's ordinary templates.
The localized card-market example and all earlier benchmark results stay unchanged.

## Workload contract

`catalog-v1` has 500 records, `record_1` through `record_500`. Each record has exactly these keys:

```json
{
  "id": "record_1",
  "title": "Ridge trail",
  "subtitle": "Survey notes",
  "description": "A record with text, not display-formatted numbers.",
  "tags": ["survey", "outdoors"],
  "fields": [{"name": "Access", "value": "North gate"}],
  "related": [{"id": "record_2", "title": "Valley trail"}]
}
```

`GET /catalog/{id}` renders a fresh document for each request. It reads the record once, from
memory (`CATALOG_SOURCE=fixture`, `CATALOG_FIXTURE_PATH=/fixtures/catalog.json`) or from
`API_BASE/catalog/records/{id}`. In-memory records are parsed at startup, not each request.
The HTTP mode fetches and parses once per request, with no response or record cache. Unknown
records return 404; upstream errors are errors, not an empty 200. `GET /api/catalog/{id}`
serializes the same record through the framework's normal JSON support. It does not return a
pre-serialized body. No marketplace view-model conversion is in either path.

The stand-in upstream is Node's HTTP server: it answers with `Keep-Alive: timeout=5` and, on the
pinned Node 26, closes a connection idle for that 5 s keep-alive timeout plus Node's 1 s buffer
(observed at 5,999 to 6,045 ms after the last answer). A read written to a pooled connection as
the upstream closes it can fail in the send, before the upstream's handler sees it. That is a
possible mechanism for a failed upstream read, reproduced here only against a test double that
closes at 5 s; it is not a diagnosis of the saved r21 catalog or r27 marketplace failures, whose
cause remains unattributed. The Corten app and every fullstack app whose client would keep idle
connections longer (reqwest's default is 90 s) are configured not to reuse a connection idle 4 s,
a second under what the upstream advertises. Spring is the exception at 1 s, since the JDK client
drops an expired connection late, and Drogon, Django and the Corten, axum + Maud and ntex native JSON clients check idle age when they take a
connection from the pool, so an expired one is skipped at checkout rather than closed at 4 s. The
full-stack [Caveats](../fullstack/README.md#caveats), item 5, list each client's setting.
`bench/fullstack/idle-close.mjs` checks that an image had dropped them when its probe requests
reached the upstream with every warmed connection idle 4.5 to 4.75 s (or closed under 4.75 s
idle before the probe) and nothing sent upstream since the warm-up, under the upstream's 5 s
close; it does not measure the configured 4 s itself. This is the pool policy alone: no retry, no
cache, and still one upstream GET per record
read. It is a correctness-only change to the timed request path: the apps' pool bounds, and the
class counters below, are timed inputs for groups measured from this point, with no performance
claim; their cost is not measured, and saved results are unchanged.

The stand-in upstream alone pre-serializes and UTF-8 encodes its records at
startup. Canonical record GETs reuse those bytes without URL parsing or an
asynchronous handler; other URL forms retain normal URL parsing. Controlled
overrides, pretty JSON, errors and exact per-record read counters still apply.
This reduces apparatus work, not the measured apps' fetch, parse, render or
serialization work. Explicit catalog-page group runs use two fixed request
workers and a coordinator in the existing upstream container, as described below.
Standalone parity checks and callers without `--fixed-workers` retain the single-process
upstream. Neither topology alone proves sufficient native capacity.

Every page uses the app's normal layout and the same `catalog.css`, with this content inside
`main` (framework-only wrappers and hydration attributes are not part of the contract):

```html
<article aria-label="Catalog record">
  <h1>title</h1>
  <p>subtitle</p>
  <p>description</p>
  <ul aria-label="Tags"><li>tag</li></ul>
  <form method="get" action="/catalog/record_1">
    <label>Field name <input name="field" value=""></label>
    <button type="submit">Filter</button>
  </form>
  <table>
    <caption>Record fields</caption>
    <thead><tr><th scope="col">Name</th><th scope="col">Value</th></tr></thead>
    <tbody><tr><th scope="row">name</th><td>value</td></tr></tbody>
  </table>
  <nav aria-label="Related records"><ul><li><a href="/catalog/record_2">title</a></li></ul></nav>
</article>
```

Repeat tags, fields and related links in source order. Empty lists keep their containers.
`?field=prefix` shows only fields whose name starts with that prefix, case-sensitive, with no
locale comparison, trimming or case folding. The input retains the prefix. The form and links
work without JavaScript; each framework may enhance navigation in its usual way. The measured
unfiltered page renders every field, without hidden rows or pre-rendered HTML. There is no
benchmark-only fast path in the framework.

## Results

### Speed Configuration

Catalog is the lean rendering workload, not a production-hardening comparison.
The standalone Corten app builds without optional response compression (load
requests use identity encoding), and its exact `PROFILE=catalog-lean` sets the
handler deadline, header timeout and send timeout to `None` through the public
`App` configuration. The catalog runner alone selects `CATALOG_LEAN=1` at build
time to omit the app's default compression feature. The JSON API group shares
this source but retains its default compression-enabled build and blank runtime
profile, including the original timers. Its HTTP
source still bounds each upstream request to ten seconds. Error logging stays
enabled. Other Corten apps and the framework's production defaults are unchanged.

Axum/Maud uses its lean router here, not its `PROFILE=matched` middleware stack.
Corten still uses its normal typed routes, escaped `html!` templates, document
layout, assets and `req.page`: mandatory page security headers, cache metadata,
error handling and other built-in stages remain framework costs. All catalog-page
contenders must now serve their HTML documents with a common header baseline:
an enforced CSP restricting inline scripts; protection against cross-origin framing
(CSP or X-Frame-Options); `nosniff`; a referrer policy no looser than
`strict-origin-when-cross-origin`; same-origin opener isolation; and explicit
permissions and cache policies. This workload draws on the
[OWASP HTTP Headers Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/HTTP_Headers_Cheat_Sheet.html);
the headers are a benchmark requirement, not a claim that HTTP mandates them.
Both data sources must serve these policies on the actual HTML response.
The correctness browser disables its HTTP cache for these visits so a
revalidated document's 304 fields cannot be mistaken for the headers of a
fresh 200 response. This does not change the app or the timed load generator.
Equivalent policies need not use identical header strings or send the same number
of bytes. This document contract adds no requirement to the JSON route and
does not require the matched profile's compression, deadlines or other middleware.
Earlier lean results did not check this baseline. Do not relabel them or attribute
an earlier throughput difference to headers without a separate measurement.

**Header-only control (not a group result).** On 2026-11-18, four alternating
off/on pairs exercised the same Axum/Maud release binary on Linux/WSL2, with
the catalog adapter from commit `af63d0eca73baa91daf8066e94491b6654b872fc`.
Each trial made 200 warmup and 2,000 measured serial keep-alive requests to
the same in-memory record. All returned the same HTML. Enabling just the page
headers increased the parsed header block from 101 to 604 bytes. The paired
increases in server-task hardware cycles per request were 15,835, 13,329,
71,996 and 23,590 (orders off/on, on/off, off/on, on/off). This checks that
the extra work is measurable on that binary; the spread and single-client
setup do not tell us how much it affects throughput or the gap to Corten.

An `unstaged` data route is not a substitute: its sandbox would disable the
catalog's working form. No output cache, pre-rendered response or framework
internal bypass is used. Both sources retain the complete page/JSON correctness
gate, browser checks, field filtering and fresh request-time rendering.

The runner selects `PROFILE=catalog-lean` for the registry's catalog-page
contenders in both correctness and timed containers. Other diagnostic adapters
retain their existing profile; richer group runners keep their production or
matched settings.
This is one supported lean recipe per contender, not an
unbounded search across runtimes, compilers or framework internals.

| Contender | Supported lean configuration |
|---|---|
| Corten | No optional response compression or handler/header/send timers; normal page stages and error logs remain. The timed requests accept no coding and name no tag, so their pages carry no `ETag`. Only lean runs of commits from `2704dba9e`, which turned compression off for this recipe, to the one before `f93b94358`, which made a build without compression decide a tag as one with it does, hashed one for each page. |
| Axum + Maud | Lean router with document headers on the catalog page, without the rest of the matched production middleware. |
| ASP.NET Razor | Minimum request/response data rates unset; native Kestrel header/keepalive timers remain at their defaults after infinite timers caused early connection closure in Linux checks. Razor rendering, source failures and logging remain. |
| Express | Production EJS view cache; no ETag generation or HTTP header/request/keepalive timers; fresh response rendering remains. |
| FastAPI | Uvicorn access logging disabled; error logging, worker count, event loop and parser selection unchanged. |
| Gin | Release mode with `gin.New()` plus panic recovery, without the per-request access logger or the 10-second header timer Gin's `Run` sets from 1.13. |
| Drogon | Gzip/Brotli disabled; warning/error logging, release build and existing thread selection retained. |

These use public [Node HTTP options](https://nodejs.org/api/http.html),
[Kestrel limits](https://learn.microsoft.com/aspnet/core/fundamentals/servers/kestrel/options),
[Uvicorn settings](https://uvicorn.dev/settings/),
[Gin router constructors](https://github.com/gin-gonic/gin/blob/v1.13.0/gin.go)
and [Drogon configuration](https://github.com/drogonframework/drogon/blob/v1.9.14/lib/inc/drogon/HttpAppFramework.h).
Different stacks still retain different mandatory stages and transport behavior;
settings not safely supported as disabled stay unchanged. In particular, Uvicorn's
keepalive setting stays at its normal value rather than incorrectly treating zero
as an unlimited timeout. Raw container evidence and reports record the selected
profile; historical evidence without it is not relabeled.

Results measured before these settings changed retain their original settings.
The next measurement establishes the lean configuration; do not relabel earlier
numbers or attribute their gap to these settings without a matched A/B measurement.

Generate a read-only report from a current `summary.json`, including preliminary or failed runs:

```sh
node bench/catalog/report.mjs bench/catalog/results/c1/summary.json
node bench/catalog/report.mjs bench/catalog/results/c1/summary.json --commit FULL_MEASURED_SHA --require-complete
```

Use the measured commit, not a branch name. The runner checks the original observations
during capture. The report checks the selection, fixture, configuration, complete pass
matrix, aggregates and dispositions in the summary. It does not replay raw files.
`--require-complete` exits unsuccessfully if any check, timed target or cleanup failed.
A successful baseline is not proof that an app saturated its CPU.

Application logs preserve both stdout and stderr directly in each raw `app.log`, including
output larger than the command's bounded in-memory diagnostic tail. Command deadlines and
log-collection failures remain explicit failures; incomplete logs are not silently accepted.
This does not disable native access logging or change measured application settings.
When a detached app start or an application, startup or upstream log collection fails or
reaches its deadline, the runner saves a `catalog-command-failure/v1` receipt before it removes
the owned container: `app-start.failure.json` in the source or preflight folder, or
`<log>.failure.json` beside the partial log. A failed detached start (`docker run -d`) writes only
its receipt, with no log file: that command collects no logs. When a started app later fails its
startup check (not running, or no published port), the runner collects its logs into
`<container>-startup-<attempt>.log`, numbered per attempt, and a failure of that collection
writes `<container>-startup-<attempt>.log.failure.json` beside it. The receipt records the
Docker client's lifetime in milliseconds after spawn (first and last output on each pipe, client
exit, each pipe's close, when and why the runner stopped it, and what the stop signalled), and the
offset, bytes and SHA-256 of what the log collection appended, hashed from the closed file. A
container is read only when Docker names it exactly and it carries this run's label. Each command makes that
check once, and its receipt is bound to the result: a log collection reads logs by the ID it
resolved, and its receipt reads that same ID, never the name again. From `docker inspect` it
keeps the restart count and the state's status, running flag, exit code, OOM flag and start
and finish times; from Docker events since one minute before the command, each event's action
and time. It keeps no health-check output, labels or other event attributes. For a missing or
foreign container (application, startup or upstream) it keeps the command's own evidence and
the refusal and queries nothing; if the verified container has gone by the time of the
receipt, it records that and queries nothing else. A detached start has no earlier check, so
its receipt's one ownership check is also its state: that inspect is not repeated. Each probe
has a 10-second bound and a probe failure is recorded in the receipt. An output write error
after another stop was accepted is recorded as `outputError` and does not change the stop's
outcome. A Docker client that cannot be started fails with Node's spawn error (its `exit` has no
code or signal) unless a stop was accepted first; then that stop decides and the spawn error is
recorded as `spawnError`. Saving the receipt is best effort and never replaces the
failure, which still fails the run; the failed start itself is never retried.
A failed detached start can create a container after the receipt's first inspection. Before
reusing its name for the next source, the runner looks for the exact app name and run label
within a 10-second reconciliation window. It requests full IDs and removes a container
only after inspecting that ID and confirming the exact ID, name and run label. Each cleanup
command starts only within the window, with the remaining time as its deadline and the
ordinary bounded stop grace. An empty search is not proof the daemon will never finish.
If removal cannot be confirmed, the runner keeps the cleanup failure and does not reuse
that name. If any starts remain unresolved, teardown lists containers once by run label
before removing the network, without repeating the name filter. It considers only
the unresolved names and shares one fresh 10-second budget across the inventory and
all inspections and removals. It applies the same ID, name and run-label checks and keeps
the first failure even if removal now succeeds. The final labelled inventory still runs
separately, uses full container IDs after a failed start, and reports a failed query or surviving resources. The startup
receipt still describes the original command and first inspection, not this later cleanup.
The new lookup, inspection, removal and final container inventory failures record only the
stage, a fixed reason or bounded exit status, and that cleanup is unconfirmed. They do not
copy Docker output into the summary.
An interrupt stops the runner from scheduling the next parity or preflight app. A detached
start already dispatched still gets its failure receipt and owned cleanup if interrupted;
an app not started gets neither a failure receipt nor a reconciliation window.
Catalog and Marketplace allow 120 seconds by default for container setup: `docker create`,
`docker run -d` and `docker start` without attachment. This includes creating and starting
the cold-start app and creating the k6 container. Attached execution (`docker start -a`)
keeps its existing deadlines for browser checks and timed loads.
Receipts cover the detached parity and preflight starts and these log collections, not the
measured cold-start create and start. Commands in a timed phase, such as k6's `docker start
-a`, take no receipt and do no receipt work: no lifetime record or clock, no receipt byte
count, no hashing, and no listener beyond their output, error and close. Their command path is
still not the one before receipts: each output chunk also passes an earlier-write-error check
and a receipt flag test, and command setup and settlement changed. Their timing effect has not
been measured.
A command succeeds only once its Docker client has exited and both of its pipes have closed,
so its output is complete, and nothing stopped it: a command stopped at its deadline or by an
interrupt fails whatever its exit code, cleanup commands included, and the first stop reason
decides which (an interrupt followed by the deadline stays an interrupt).
On Linux the client leads its own process group, and the runner signals that group only while
the client has not exited: Node has not reaped it, so its PID, which is the group's ID, is still
reserved. The stop sends SIGTERM to the group and, two seconds later if the client is still
running, SIGKILL. Each signal is checked and sent from an event-loop callback of its own, never
from the code that requested the stop: libuv reaps every exited child in one batch before it
reports any of their exits, so a stop requested from one client's exit callback could otherwise
see another client as unreaped after it was reaped. Once the client has exited the group is
never signalled again, because a successful probe cannot tell the original group from a new
one that took its number. This is a deliberate rule: a group member that ignores SIGTERM and
outlives the client is not killed. If it holds a pipe, the runner releases the pipes at the
bound and fails the command, recording
that the client exited while its output stayed open. Owned Docker containers are still removed
independently, so this does not leave a browser or k6 container behind. Nothing is signalled
for a client that had already exited before the stop.
On Windows tree cleanup is best effort: `taskkill /T /F` receives a bare PID and gets three
seconds to stop the client's tree. It is not run for a client that has already exited, and it
is abandoned at 4.75 seconds. If it fails, cannot start or takes longer than three seconds,
whatever its exit code, a client still running is killed through its own handle, and the
helper's outcome is recorded.
A signal that fails (to the group, to the client's own handle, or the helper's own kill) is
recorded and never ends the stop early: the first stop reason still decides the outcome, the
pipes are still released at the bound, and a helper still running then is abandoned without
holding the runner.
A process that left the group (a new session) or the `taskkill` tree, or a group member that
outlived the client, can still hold a pipe after the client exits. The runner does not stop
such a process: five seconds after the stop it stops reading, so the command settles as a
failure that says its pipes were released without end of file, instead of waiting forever. A
client that is somehow still running then is left running, no longer holding the runner, and
the failure says so.
Startup failures include the container's actual exit state and application log. A checker
failure without a valid record-response failure receipt retains its original diagnostic
(including browser/style assertions), rather than replacing it with a missing-file error.
Such failures remain incomplete and block timing; they do not become replayable negative
attempts or passing checks.

The runner checks the fixture, checker and tool identities, cold probe, k6 summaries,
worker observations, cgroup counters and Docker samples as each phase completes.
It checks participant lifetimes and cumulative CPU counters by container ID across
phases, then checks the final owned-resource inventory. The report checks the
requested commit, matrix, metrics and verdicts in the summary. It does not replay
raw files or certify host isolation.

Dependency input: this refresh moves the Corten app's brotli from 9.1.1 to 9.1.3 and zstd from
0.14.3 to 0.14.4, with other crates it shares with the workspace lock ([#1767 The catalog and marketplace Corten apps lock brotli 9.1.1 and zstd 0.14.3 behind the workspace lock, so those benchmarks time a compression stack CI no longer tests](https://github.com/corten-run/corten/issues/1767)).
Compare a new run with an earlier one as a changed dependency input: no speedup from the move was
measured, and r21 stays pinned to its recorded source, `4225a2837`.

The proposed [marketplace v2 contract](../marketplace/README.md) retains a richer app workload
while requiring equivalent request-time localization. It is groundwork, not a measured or
ready-to-run replacement for catalog or the historical marketplace suite.

## Running it

From the repository root, with the Node version in [`.node-version`](../../.node-version), Docker
and Playwright Chromium installed:

```sh
npm ci
npx playwright install chromium
node bench/catalog/fixtures.mjs
npm run check:catalog
node --test bench/catalog/check.test.mjs
node bench/catalog/run.mjs c1 --build --check-only
```

To check only Proa, run `node bench/catalog/run.mjs c2 --apps proa --build --check-only`.
It uses the same fixture and API checks, including all JSON records and Chromium profiles.
Proa source-only changes select this job rather than unrelated Catalog adapters or JSON-only jobs.
Shared changes still select the full hosted matrix. The standalone twenty-app default and the
official `--group catalog-page` membership are unchanged.

For a standalone parity run, add `--runtime-versions` to `--check-only` to record app runtime
observations in each app's `runtimeObservation` in `summary.json`. After fixture parity succeeds,
the runner launches one version command in a new container, without networking, checkout mounts
or image pulls. It disables image health checks and blanks Docker's standard proxy variables
instead of inheriting the client's proxy configuration.
It checks the acknowledged container ID, run label and image ID before recording the result.
This checks what shipped in the image, not which executable the parity process loaded. Without
`--build`, the observation describes the reused image, not the current recipe. A missing probe,
failed parity, probe failure, or unknown output records a reason rather than substituting the host
or a declared version. Output over 4 KiB is refused before parsing; no raw probe output is
saved. Laravel reports PHP and FrankenPHP from the FrankenPHP binary, not PHP CLI. The .NET values
are installed shared runtimes, not evidence of which version the host resolved. Phoenix reports
Elixir, OTP major and ERTS from the release and, when the file is present, the OTP patch used to
build the release as `otpBuild`. Older Phoenix images without that file report no OTP patch.
See [build-toolchain evidence](../workloads/deployments.md#build-toolchain-evidence-in-native-images).

Timed runs do not launch version probes. The optional probe is for standalone parity only.

Catalog Contract and the Catalog observer diagnostic run on hosted Ubuntu 26.04. This is the
host for CI parity and diagnostics, not the host measured by a catalog round. Its job times
are not benchmark results. Runner steps use the exact Node in `.node-version`. The harness's and
the Gin, Drogon, Topcoat and Leptos cells' browser checks run in Playwright's image for the
`@playwright/test` version in `package.json`, with the Node 26 that image installs by major
version, which can differ in patch; their image step prints both versions in its log, or warns that
the image's version is unavailable when its bounded probe fails. The Nuxt cell launches that image
itself and does not print its Node. `runner.test.mjs`'s shell tests run the image steps, that probe
and the guarded check commands in bash; only the probe test also needs GNU `timeout -k`. A local
host without bash skips the shell tests, and one without GNU `timeout` skips only the probe test,
each with its reason; hosted CI always runs them.

The Gin, Drogon, Topcoat and Leptos parity jobs set `net.ipv6.conf.default.disable_ipv6=1`
before starting containers. This keeps new Docker interfaces from acquiring IPv6 link-local
addresses. On the host network, Chromium can abort requests with `ERR_NETWORK_CHANGED`
about two seconds after an address changes. Existing host interfaces keep IPv6.

The harness adds Google's Docker Hub cache to its hosted runner's Docker daemon before starting
the browser container. Docker-backed checks in that container use the runner's socket, so their
pinned pulls try the cache before Docker Hub. The shared mirror helper checks the reload within
its deadline; a failed setup still fails the harness. The image pins and benchmark hosts are unchanged.

On pull requests and pushes to `main`, the hosted Leptos cell reuses only the Dockerfile's
`tools` stage, from a completed, successful Catalog run on this repository's `main`.
Manual dispatches use the ordinary builder. Reuse checks the downloaded archive's digest
and the declared size and digest of each referenced OCI blob before importing it into a private
builder. A missing cache or unavailable download uses the normal build. A mismatch is refused;
if the verified archive cannot seed the private builder within 90 seconds, both parity checks
use the ordinary builder. The key binds the Dockerfile, platform and BuildKit image. Catalog
and Marketplace still build their production images and run both sources. Only a completed
cached `cargo install cargo-leptos` vertex in the seed solve counts as a hit. Set the Actions
variable `CATALOG_LEPTOS_TOOLS_CACHE=false` to turn reuse off. To check what reuse saves,
compare cold and warm job durations excluding queue time: use the separate lookup, download,
verification, seed, export and upload steps, the tools and app compilation entries in
`build-leptos.log`, and the source check timestamps in `run.log`. Reuse does not apply to
benchmark runs or change saved evidence.

The generator explicitly gives only its public synthetic `fixtures/catalog.json` mode 0644
and its `fixtures/` directory mode 0755, including when regenerating under umask 0077.
Non-root native image users can read the read-only mount without opening checkout parents,
results, campaign state or audit files. Gin's production image likewise makes only its
public static assets readable and their directories traversable before switching to `nobody`.

The default check-only inventory is all twenty page apps in `fullstack/apps.mjs`, not its JSON-only
ASP.NET AOT app. `--apps corten,axum-maud` selects a subset for development. Each app is built
in its existing production image, except Corten's standalone `corten/` app, which uses the
local framework without the marketplace's localized model. Catalog image tags are
`cb-catalog-<app>` so they do not replace the marketplace images.

### Explicit catalog-page group

Use the [remote runner](../REMOTE.md) for measurements:

```sh
node bench/remote.mjs --group catalog-page
```

The registry selects eight apps. Each must pass the page and JSON checks in both
sources before timing. Only the page is timed. Publish with
[`bench/results/publish.mjs`](../results/publish.mjs), which takes its comparative
tables from the report, including failures and incomplete cells.

### Completed timed request outcomes

A completed attempt with observed request failures is not a baseline. An incomplete
attempt is not a measured failure of the target. Neither verdict diagnoses a cause.

All functional checks still pass before any timing. Warmup remains strictly
successful. Every requested app/source/pass and fixed/64-user/256-user phase
is retained, including phases after an observed timed request failure. No app,
pass or unsuccessful request is filtered or retried. Request settings, CPU and
memory budgets, duration, warmup, fixed rate and pass count are unchanged.

<a id="connection-lead-in"></a>
The warmup, 64-user and 256-user phases open their connections before they are timed. Each
user sends one `GET /health/live` in a three-second lead-in, and the timed scenario then starts
on those connections. Many servers accept one connection per event-loop turn: when 256 users
connected at once to a busy app, the last ones waited past the 10-second request timeout
([#3667 Catalog Page FastAPI loses requests at 256 users](https://github.com/corten-run/corten/issues/3667)).
The lead-in is in no request count, rate, latency or failure; its few requests are in the app's
CPU counter. Any answer opens the connection, and a user the app has not accepted by then
connects in the timed phase, where its wait counts. The fixed-rate phase has no lead-in. Do not
compare the 64-user and 256-user rows of rounds before this change with later ones: a user who
was never served left the others a shorter queue.

FastAPI's page over HTTP can still time out at 256 users, later in the phase. That is its client's
own behavior and stays in the results: HTTPX's connection pool can give one idle connection to
several waiting reads, only one of them gets it, and the others have to try again. The slowest
reads are those that lose most often. The app keeps HTTPX's pool as it is, because a FastAPI app
with the same client meets the same limit.

The k6 producer adds exhaustive counters for successful responses, request
timeouts (native error code 1050), HTTP 429/5xx responses, and invalid/unclassified
responses. HTTP errors may use a different representation, such as Problem JSON
or plain text, but remain failed requests, never successful pages. Unknown transport
errors, other status codes and incorrect content types on 200 responses are not
completed target outcomes. Each active VU initializes all four counter series with
zero once, then increments only the request's classified outcome. This retains
zero-valued categories without four counter updates on every request. A failed
request also adds one to its class: `catalog_failed_http_429`, `_http_502`,
`_http_503` and `_http_5xx` split the HTTP errors, and an invalid response is
`_transport` (k6 got no response for a network reason: a non-TCP network, TCP, TLS or
HTTP/2 error code) or `_other` (a generic, invalid-URL, DNS, blocked-host or
response-decompression error code, another status or a wrong content type). A success
never reaches that classification and no class series receives a sample, so a run
without failures emits exactly the samples it did before the split; k6 reports only
series that received a sample. The six class Counters are still created at init and a
series that received a sample. The runner compares error totals, named checks, threshold
crossings and the native exit. A normal exit 99 needs a matching threshold failure.
A signal, timeout, interrupted command, failed sampler or incomplete response cannot
be counted as a completed phase. Closed-loop drops contradict the executor. A fixed
drop requires observed target CPU pressure and spare generator and upstream capacity.
The report shows successful and attempted rates separately and keeps the failed passes.

### Fixed upstream workers

The `node-cluster-2/v1` apparatus uses exactly two
long-lived Node request workers and one coordinator, all inside the unchanged
2-CPU/512-MiB upstream container. Each Node process has a 64-MiB V8 old-space cap;
this is not an increase in container memory. There is no respawn, retry,
adaptive worker count, proxy allocation or app/load budget change. JSON API uses
the same worker protocol for each payload.

Record GETs retain the encoded-byte fast path and local exact counters. The
coordinator accepts connections and hands them to the two workers in strict turns,
so the workers' open connections start equal; how evenly reads follow depends on how each app
reuses its connections. Node's cluster round robin does not take strict turns: a worker gets the
next waiting connection as soon as it acknowledges its last, and in one measured burst of 64 one
worker ended up with 38. The coordinator passes
connections, never individual HTTP requests; otherwise only administrative
operations cross worker IPC. Reset/status/override freezes both workers,
applies one shared epoch, requires both acknowledgements, then releases queued
requests. GET control takes a frozen snapshot and sums each worker once. The
control response adds the epoch, coordinator identity and both worker receipts;
record routes, bodies, status controls and pretty overrides are unchanged.
Missing/late acknowledgement, worker loss, identity change, observation overflow
or bounded administrative/request queue overflow terminates the apparatus.
Readiness requires both listeners; shutdown closes both workers. The separate
POST `/__catalog/observe` endpoint starts/stops bounded phase CPU observations
without resetting or changing ordinary control state. An observation still active
49 seconds after its requested length terminates the apparatus; the timed phase
begins it after its CPU read, just before `docker start -a`, and sends its end as soon as
that command settles, without waiting for its samplers.

Each `*-workers.json` binds source, actual upstream container/image/lifetime and
budget to all three roles. Identities use PID, Linux process start ticks, boot ID
and cgroup-v2 identity. Raw samples retain monotonic nanosecond read windows,
wall milliseconds and cumulative `process.cpuUsage()` microseconds. The nominal
interval is 500 ms, with no gap above two seconds; a short final interval is
merged into the preceding interval. Missing windows, counters moving backwards,
epoch changes and churn fail the run, including across source/app/pass boundaries. If a phase
fails after its reset, its saved worker boundary becomes the next phase's continuity baseline;
the failed phase still makes the run incomplete and unpublished, but does not create cascading
epoch errors in later phases.
Portable test identities cannot qualify native evidence.

On attributed API negatives, each worker AND the coordinator must have sampled
peak CPU strictly below 80% of one core, and upstream container peak must be
strictly below 160%. Aggregate headroom cannot excuse a busy/skewed worker.
On the default four-CPU layout generator peak must stay below 320% wherever
headroom is required; failed warmup, closed-loop drops and
the fixed-drop target-pressure rules apply even if other phases succeed.

After all native correctness checks, before repeated timing, the runner makes
one bounded first-host qualification attempt with the unchanged Corten image:
fixture warmup/sat256, then API warmup/sat256, using the round's existing full
warmup/duration and VU settings. All four must have successful requests, zero
drops, complete worker/container observations, generator and upstream headroom,
and owned app cleanup. These observations live under `preflight/`, never in
official repetitions or aggregates. A refusal stops timing and runs the same cleanup.

### Remote Catalog runs

Every selected app must pass checks in both sources before **any** load runs. Checks compare
all 500 JSON records with the fixture, representative pages and filter prefixes with the
contract, and computed styles and element geometry with an independent static reference.
Desktop and phone, light and dark, with and without JavaScript each submit the GET form and
follow a related link. API probes change upstream records between requests, require exactly
one read, reject a forwarded pre-serialized JSON body, and exercise upstream failures.
The Nuxt parity job also checks that the built Home chunk is not requested after hydration
on cold or related catalog routes, but is prefetched after a client transition out of the
catalog. The header opens Home with or without JavaScript and retains keyboard focus
across in-app catalog transitions. Script and stylesheet failures still fail the checker.
`styles.mjs --check` checks all twenty-one stylesheet copies byte-for-byte. After changing
`catalog.css`, run `node bench/catalog/styles.mjs --write` and rebuild the images.

Each source, app and target starts a fresh container per pass, measures container-start to
first complete 200 response, warms for 30 seconds, then runs 60-second fixed-rate (150/s),
64-user and 256-user phases, with [a lead-in](#connection-lead-in) before each except the
fixed-rate one. `--duration`, `--warmup`, `--rate` and `--passes` allow bounded
development runs; they are recorded and must match for a comparison. Cold start is **not**
process-exec time: it includes Docker's container startup and the probe's polling interval.
Load requests use identity encoding, no validators and no response-body cache. CPU comes from
the app's cgroup counter, memory and sampled utilization from `docker stats`; raw output,
image IDs, fixture hash, commit and dirty status are retained. An API stand-in's utilization
must also be inspected before attributing a throughput ceiling to an app.

The remote runner sets the app, upstream and generator CPU sets. Before creating
results or containers, Catalog Page checks that every pin names CPUs on the host
and that `CATALOG_API_CPUS` (or the host when unpinned) provides at least two
logical CPUs, one per upstream request worker. The generator
budget is specific to the recorded layout; do not mix layouts in one comparison.
The runner records the layout and verifies the same strict peak limit (below 80% of
the generator's quota) in preflight and in every timed phase on wide layouts, including
successful responses. A phase without headroom is not comparison evidence. The browser
checker and first-response probe retain their original four CPUs (4–7), and the
observer keeps its original placement. Wide runs record the cold probe's budget
and sample the running generator's host PID, kernel cgroup membership, effective
CPU set and quota ancestry throughout each phase. The runner rejects a missing window
(more than two seconds) or a restricted sample. These are sampled limits, not
continuous tracing. A requested Docker limit alone is not evidence of available CPUs.

An existing round directory is never overwritten,
including a failed or check-only round. Failures and cleanup errors make the command fail;
only containers and the network with this invocation's ownership label are removed. The
runner does not create cloud machines or operate the fullstack/nightly state. The CI
`Catalog Contract` workflow builds each framework a change selects and runs both of its
sources, but does not publish performance numbers. `scripts/benchmark-scope.mjs` selects them
from the pull request's merge commit against its first parent. For a push to `main`, it includes
paths changed since the most recent eligible successful Catalog push run, so an earlier
unchecked change can still select an app. A change to the directory of an app the matrix lists selects that app
and the apps that share a driver it changed (`aspnet-aot` runs the JSON jobs instead), a change
to the framework's Rust inputs (`crates`, `Cargo.toml`, `Cargo.lock`, `.cargo`, the toolchain
files) or to `bench/catalog/corten` selects Corten. The standalone Corten Cargo manifests and locks under
`bench/marketplace/corten` and `bench/live/apps/corten`, and this guide
select Corten and both JSON jobs. The standalone multicore topology checker
(`bench/workloads/multicore/topology.mjs`) and its dedicated `multicore-topology.test.mjs`
use the same selection and retain the workload and Benchmark Evidence checks. The workload CI test (`ci.test.mjs`)
also selects Corten and both JSON jobs and runs in `npm run check:workloads`.
The [server dependency refresh note](../fullstack/server-refresh.md), Fullstack guide,
standalone round helper (`round.mjs`), summary (`summarize.mjs`), paired counter (`count-pairs.mjs`, `count-perf.mjs`),
and the `count-pairs.test.mjs` and `round.test.mjs` suites have the same selection. Both suites still
run in `npm run check`. The Catalog harness and Benchmark Evidence checks still run. The separate
Live Phoenix `mix.exs` and `mix.lock` select Benchmark Evidence and its kernel check, not Catalog
parity or JSON. Catalog Phoenix still uses its own Mix manifest and lock. A change to the benchmark's
other shared inputs, to an app directory the matrix does not list yet, or to the workflow
selects them all. Editing the Catalog policy (`scripts/ci/catalog-scope.mjs`) or shared scope
script selects every app. Request Cost does not load the Catalog policy; an edit confined
to it does not count requests. Editing only the tests runs them in `npm run check` without
selecting an app.
A manual run or a push without a usable base and diff also selects them all;
a change to none of these builds none
([Checks](../../CONTRIBUTING.md#checks)).

Editing only the Catalog Docker cleanup test, `bench/catalog/cleanup.test.mjs`, keeps
the Catalog harness, Corten parity, both JSON jobs and Benchmark Evidence without
rebuilding other adapters. The harness runs that test against real Docker on Linux.
Shared Catalog source and other Catalog test files still select every adapter.

The workload guide and its CI test keep the Catalog harness, Corten parity and
both JSON jobs; Benchmark Evidence and the kernel checks still run. Changes to
the workload registry or shared contracts still select all Catalog adapters.

Fullstack Browser's `README.md` and `runner.test.mjs` keep the Catalog harness,
Corten parity and both JSON jobs. Benchmark Evidence and the kernel checks still run
for those paths. Other Fullstack Browser files use the shared-input rule.

The Leptos and Topcoat `Cargo.lock` files, Rails `Gemfile.lock` and `README.md`, and
Laravel `composer.lock`, `Dockerfile`, `README.md` and `test/inputs.mjs` under
`bench/live/apps` belong to separate Live builds and their checks.
They do not select the Catalog harness, parity or JSON jobs; the scope job still runs.
The corresponding locks under `bench/fullstack/apps` still select their adapters.
Benchmark Evidence and the kernel checks still see these files. Other files under
`bench/live` use the shared-input rule except the Corten manifest and lock listed above and
`bench/live/review.test.mjs`. That review test keeps the Catalog harness, Corten
parity and both JSON jobs, not other adapter builds. It runs in
`npm run check:groups:host` and still selects the kernel checks.

The workload-only `bench/workloads/deployments.test.mjs` does not select Catalog
harness, parity or JSON jobs. It runs in `npm run check:workloads` and still
selects Benchmark Evidence and the kernel checks. The production deployment
code still uses the shared-input rule.



The runner creates the shared upstream container with `--pull=missing`. Docker reuses
the pinned Node image for the requested platform or downloads it within the ten-minute
preparation deadline. The runner does not retry this create. The round folder retains
its output in `prepare-upstream.log`.
Starting that same container has a separate 120-second deadline, followed by the
20-second health check. The runner reports preparation and startup failures separately.
Inspections, logs and cleanup still default to 30 seconds.

The runner uses a version-matched Playwright container for browser checks. If the image
is missing, the runner allows ten minutes to pull it. After a timeout it tries once
more for ten minutes only if the first client exited and the log was written and closed
without error. Both attempts append to `pull-checker.log`. Removing its owned
container also removes detached browser processes after a timeout or interruption. To exercise
that Linux cleanup regression locally, run `CATALOG_DOCKER_TESTS=1 node --test
bench/catalog/cleanup.test.mjs` in a shell that supports this environment-variable syntax (or
set the variable separately in PowerShell). The same variable runs the failure receipt's probes
against a real container in `bench/catalog/output.test.mjs`. The ordinary harness tests do not
require Docker. If the cleanup regression fails before teardown and teardown also fails, the
test reports the first failure as the cause and reports the cleanup failure separately.

The opt-in native Gin permission regression builds the real Dockerfile from a Linux
0700-directory/0600-file context and generates fixtures under umask 0077. It retains the
runner's CPU quotas and optional `CATALOG_*_CPUS` placement, native non-root user and complete
fixture/API page, JSON, style and browser checks, then removes its containers, image, volume and network:
`CATALOG_GIN_DOCKER_TESTS=1 node --test bench/catalog/gin-permissions.test.mjs`
(set the variable separately in PowerShell). CI enables it only in the Gin parity job,
not the short harness job. It needs the installed root Playwright dependencies. This is
correctness evidence, not timing or dedicated-host qualification.

An initial JSON record response violation is checked against the canonical records
at capture. Every started request must have a complete response, the upstream
must be reset/observed healthy, and the owned checker must have normally exited one, without
OOM, timeout or cancellation. `checker.json` retains actual checker/app/upstream identity,
source, CPU/memory and lifetime observations; unrelated image environment is omitted.
Every selected app/source is still checked. Any proven negative gates all group timing;
no successful subset is measured. The runner exits unsuccessfully. Missing responses,
browser assertions, network errors and incomplete cleanup are not target evidence.

Before it starts another navigation or accepts a profile, the checker gives scripts and
stylesheets already in flight up to ten seconds to finish. A stalled asset still fails,
as does a genuine request failure. This is not a wait for all network activity.

On failure the browser check reports the JavaScript mode and up to 16 Chromium script or
stylesheet observations already received, even if a style or markup assertion failed first.
Each identifies the numbered checker steps at request and failure and the main document by
its network loader (a new document number on reload), or says unknown. An HTTP error and a
later network failure can describe the same request. A failure reported during the next
navigation still fails the check. Its timing alone does not explain the abort.
Chromium may omit a terminal event from the diagnostic session during teardown. In
that case a pending request is shown as such, not identified as the failed request by URL.
With JavaScript disabled, Chromium's CSP blocks for scripts are listed after other
confirmed failures so a page of blocked preloads cannot crowd out a stylesheet or HTTP error.
Pending requests follow confirmed observations; if space permits, both kinds are shown.
This display order does not excuse any failure.

Browser checks prove functionality, not interactive timing.
