# Native production profile

`PROFILE=matched` enables Django's CSP and gzip middleware, host validation from
`HOSTS` (comma-separated), and a 2 MiB in-memory form-data limit. Security and
clickjacking middleware and page/form CSRF protection remain enabled. Dynamic
responses use Django's private/no-store cache headers and a Permissions-Policy;
WhiteNoise retains its native static caching. `/health/live` has no upstream
dependency. The default profile's middleware, hosts and limits are unchanged.

## Deployment

The default build retains the original three synchronous Gunicorn workers and
does not install Granian. `docker build --build-arg PROFILE=matched` selects a
separate production stage with `granian==3.0.0`; its default command executes
`start_matched.py`, which replaces itself with Granian's native WSGI CLI. The
application, templates, source fetch/parse and CSRF remain Django's normal WSGI
path, with no ASGI adaptation or shared proxy/renderer/application-level cap.

The original qualification found that Gunicorn 26.2.0 sync workers ignored
`worker_connections`, gthread's initial-data wait occupied request threads,
partial headers lacked a deadline, and the native ASGI worker did not enforce its
connection count. The default image now pins Gunicorn 27.0.1; these are findings
from 26.2.0, not a retest of 27.0.1. The same qualification observed Uvicorn's
immediate overload 503 rather than the qualifier's queued admission behavior.
Granian 3 also answers 503, after a second in the queue, so this no longer tells the
two apart; the header deadline below does.
See [Gunicorn 26.2.0's worker source](https://github.com/benoitc/gunicorn/tree/26.2.0/gunicorn/workers)
and [Granian's native settings](https://github.com/emmett-framework/granian/blob/v3.0.0/README.md).

The servers were probed again for Granian 3. Gunicorn 27.0.1's threaded worker
(three threads) and Uvicorn 0.58.0 can limit connections, but both left an
unfinished request head open past 40 seconds, and eight such heads, or 950 idle
connections, kept Gunicorn from answering others. Granian closed the head after 30
seconds and answered in both cases, so it stays the matched server.

The matched command explicitly selects one worker, one Rust runtime thread,
one runtime I/O blocking thread, and at most three Python blocking request threads.
The supervisor, worker and every native thread are charged to the same application
container (1 CPU, 1 GiB); this is not three CPUs or a claim of equal runtime cost.
Three request threads preserve the baseline's nominal concurrent-handler count,
not its process topology or GIL behavior. Actual processes/thread counts are saved
before/after qualification; native housekeeping threads can also exist.

`MAX_CONNECTIONS` (default 1000) becomes Granian's `--backpressure`, which is per
worker, so exactly one worker is intentional. Up to 2.8 it capped accepted
connections. Granian 3 has no connection cap: the setting limits the requests
queued for Python, a request past it waits up to `--backpressure-timeout`, and one
still waiting then gets an empty `--backpressure-response`. Both stay at Granian's
defaults, 1000 ms and 503. Corten, ASP.NET Core, Next.js, Express, Gin and FastAPI
apply the 1000 limit to connections in this profile; Topcoat, Leptos, Drogon and
Spring do not apply it, and the bounded qualification does not test it. The marketplace load opens at most 1000
connections, with one request at a time on each, so only a phase whose requests are
already timing out could reach the limit. Under ASGI the queue empties into the event
loop, so the setting does not bound the async views' concurrent requests. HTTP/1 uses
an 8192-byte buffer and a 30000 ms header-read timeout, not a fabricated application
timer. These are header limits, not a universal request/body/write deadline.
The source's existing requests timeout remains 10 seconds (not an absolute total
deadline against a trickling upstream).

## Limits And Verification

Django's upload setting limits parsed form data, not every raw request body or
uploaded file; it is not a blanket transport-level body limit. Neither a native
read timeout nor a worker timeout is a universal absolute request deadline.
Conditional GET and dependency readiness are not claimed by this qualification.

Build and run the bounded marketplace qualifier and complete browser gate on
the fresh matched image:

```sh
npm ci
docker build --build-arg PROFILE=matched -t cb-marketplace-django-granian:local bench/fullstack/apps/django
node bench/fullstack/apps/django/qualify-production.mjs bench/fullstack/apps/django/work/granian cb-marketplace-django-granian:local
```

The helper mounts fixtures only, not application source. It runs fixture and API
modes, records raw qualification in `*-bounded-qualification.json`, the actual PID 1 command, image identity,
deployment/process/thread inventory, complete browser results and server logs,
then removes its containers and network. Run the commands from the repository
root: before creating results or starting Docker, the helper checks the checker's
resolved `@playwright/test`, `playwright`, and `playwright-core` versions against the
root lockfile and loads the checker's Playwright entry without launching a browser.
It then uses the matching Noble image. This is capability and
functional-parity evidence, not load/performance evidence. A missing feature
leaves `eligible: false`; failures are retained and the helper exits nonzero.
Connection-flood resistance: not measured.
The baseline image must never be relabeled as the production image, or vice versa.

## Mixed ASGI Candidate

The app-local candidate for [#1304 Benchmark parity: Django in approved workload groups](https://github.com/corten-run/corten/issues/1304)
is built with `--build-arg PROFILE=matched-asgi`. It inherits the matched image's
settings (`PROFILE=matched`, including host checks, CSRF, CSP, gzip, WhiteNoise,
and private/no-store dynamic responses). Its command migrates the same SQLite
schema and runs `start_mixed_asgi.py`. Granian retains the one worker, native
HTTP/1 limits, `--backpressure` and runtime-thread settings, but selects ASGI, with
WebSocket handling disabled and one Granian blocking thread rather than the
WSGI-only pool of three. Django's sync middleware, rendering and ORM may still
use Python threads; record actual thread/process counts on the pinned image.
New default Mixed builds use the `defaults-asgi` stage and the same async
routes, without opting into the matched settings or server limits.
The ordinary Gunicorn image, matched Granian WSGI and live Uvicorn entry points
keep their existing commands, settings and routes.

Only the marketplace page/form and marketplace record JSON callbacks differ in
this URL configuration. An async view awaits one HTTPX read for API mode (none
for a fixture), forwarding that request's traceparent and validating the
complete record before use. A worker owns its pool for the ASGI lifespan;
connections idle for four seconds are not reused. Django handles
`http.disconnect` and cancels the awaited read, including a held body. There
are no redirects, retries, early responses, or synthetic request headers. The
ten-second bound covers the entire HTTP read; a page/form deadline returns a
native 504 and cannot append an alert. The JSON route retains native JSON
serialization and its generic 500 for read/parse failures. The page uses the
same Django template, formatters, ORM and session readback as WSGI. The
candidate keeps its own render-and-write callback so WSGI's original callback
and per-request calls remain unchanged. A write already in the synchronous
ORM is not a rollback-on-disconnect promise.

From this app directory, with the three requirements files installed, run:

```sh
python -m unittest -v test_mixed_asgi_socket.MixedAsgiSocketTests test_mixed_asgi_socket.SocketTimingTests
```

The fixture runs both Granian interfaces with temporary databases and real
sockets. It measures from just before caller shutdown to the first upstream
EOF/reset on the same monotonic clock: three held-header locale cases and a
held-body case must close within 500 ms on ASGI and not on WSGI. For the 504
case, the response and upstream close must both arrive between 9.75 and 10.75
seconds, with at least nine body writes and no gap over two seconds up to
closure, so an inactivity-only timeout cannot pass. It also checks native
security, gzip, CSRF, alert readback, JSON validation, fixture bypass, and
localized HTML equality apart from the generated CSRF token.

The Catalog workflow's Django cell runs the named tests via `docker exec`
inside the isolated ASGI image. The image runs its own default command;
`ShippedAsgiSocketTests` checks cancellation and a migrated alert write against
that running app on port 8080. These diagnostics do not qualify the Mixed
workload or replace the browser and native production gates.

The standalone Mixed runner accepts `--build --profile matched
--django-deployment django-granian-asgi`. Only Django's immutable-context
build uses `PROFILE=matched-asgi`; both sources and all stages use the same
inspected image and retain `PROFILE=matched` at runtime. A source audit must
name this deployment and build profile, not the WSGI deployment. The saved
execution replay checks the image identity, startup command and settings.

Dedicated Mixed campaigns bind the deployment in `mixed-production-asgi-webflux`;
the prior `mixed-production-django-asgi` recipe selected only Django ASGI.
The legacy full-campaign recipe, the other groups' WSGI selection and the live
Uvicorn option are unchanged. `bench/workloads/deployments.mjs` lists the exact
Mixed-only build and launch configuration without marking it qualified.

Before timing, obtain an independent audit against the exact committed inputs
and archive. The pinned Linux run must show one request, zero completed, one
cancelled and zero pending within the unchanged bound in each of the three
original API cancel cells, then pass the full Mixed native and production gates.
The loopback fixture is not that evidence.
