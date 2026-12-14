# Marketplace v2

`GET` and form `POST /marketplace/{locale}/{id}` render a native Thymeleaf page.
`GET /api/marketplace/{id}` uses Spring/Jackson to serialize the numeric record.
Locales are `en-US`, `fr-FR`, and `de-DE`; legacy routes are unchanged.

The shared Thymeleaf layout quotes the colon-bearing htmx attribute name in its
`th:attr` assignment. Marketplace pages disable inherited boosting; other pages
retain it. Both branches render through the native template engine in the tests.

The catalog and marketplace JSON endpoints use Spring `ProblemDetail` and Jackson
for missing records (404), method errors (405, retaining `Allow`) and upstream
HTTP/parse failures (500 without exception details). Native `HEAD` suppresses the
body for both success and failure. This handling is limited to `/api/catalog/`
and `/api/marketplace/`; other page/form errors retain native handling.
Error classification uses Spring's parsed request path and native path patterns,
so percent-encoded and matrix-parameter aliases retain the same JSON behavior as
the canonical routes. The aliases remain enabled; non-JSON routes stay native.
Catalog and Marketplace record JSON reads use one ten-second deadline for headers
and body in every profile. The deadline cannot interrupt a stalled DNS lookup of the
upstream host; that answer waits for the lookup to return. They use one pooled Apache
HttpClient per source, which discards a failed connection before the error reaches
the handler, and wait for the deadline's cancel to return before answering.
The pool evicts expired connections and connections idle for one second without waiting for another request.
Catalog HTML reads and default-profile Marketplace page and form reads have no
explicit request/read deadline. Matched Marketplace pages and writes keep the
Spring factory's timer.
On the JSON routes a non-200 status is classified only after the body read
reaches its framed end. A complete 404 within budget is missing; a truncated or
stalled 404 is an upstream I/O failure (500). A complete record or missing
response cannot win the deadline just because the timer's abort is still queued.
The bytes of non-200 responses are discarded, not parsed or returned. Successful
reads still use the same typed Jackson parser.

`MARKETPLACE_SOURCE=fixture` loads `MARKETPLACE_FIXTURE_PATH` once at startup
(default `/fixtures/marketplace.json`). Otherwise each request reads one record
from `${API_BASE}/marketplace/records/{id}`, with redirects disabled and no cache.

ICU4J supplies currency/number formatting, locale-aware target-price parsing, and
CLDR plural selection, including French million `many`. Mutable formatters belong
to the current request. Marketplace uses normal full-page form/link navigation;
the existing htmx runtime is still loaded.

Labels and CSS are byte-identical copies of `bench/marketplace/labels.json` and
`marketplace.css`. Run focused native checks from this directory:

```sh
mvn -B test
```

After `mvn -B package`, run `node --test json-http.test.mjs` for the shared JSON
HTTP gate: both 500-record payloads, fixture/API sources, missing records, uncached
upstream changes and upstream errors. It starts throwaway local Docker JVMs with
no profile overrides and removes them and its temporary fixtures afterwards.
On native Linux it adds Docker's `host-gateway` mapping for the host upstream;
Windows and macOS retain Docker Desktop's built-in host resolution.
The native Java tests separately cover `GET`, `HEAD`, methods and malformed JSON.
These checks establish functional JSON behavior, not load or production readiness.

## Native alert sessions

Accepted marketplace POSTs append one alert to the native servlet session. Spring
MVC/Jackson serves `GET /api/alerts` as `[{item_id,email,target_minor}]` in insertion
order, without creating a session for a new reader. Servlet session IDs are not
adopted from unknown caller cookies. Cookies are HttpOnly, SameSite=Lax, cookie-only
(no URL session IDs), and Secure on HTTPS under the servlet container's defaults.
Servlet session expiry applies; restarts lose these synthetic in-memory alerts.

The session mutex protects appends and snapshot reads, including concurrent requests
that add the first alert to an existing session. ICU validation returns both its
localized message and half-up rounded minor units from one parse. Targets beyond
signed 64-bit minor units are rejected. Missing/invalid inputs and missing records
do not append. Marketplace POST rejects cross-site Fetch Metadata or a different
Origin using the servlet request's scheme and Host. This app has no Spring Security
dependency; none is added or disabled. POST responses and readbacks are no-store.
For the Hardening TLS edge only, `MARKETPLACE_PUBLIC_ORIGIN=https://localhost:8080`
requires that exact Origin on marketplace form POSTs to the configured authority,
including its port, even over plain HTTP upstream. It does not use forwarding
headers. Other authorities keep the original check, including the direct
`http://127.0.0.1:8080` preflight; the edge's Host check and the form's
cross-site Fetch Metadata refusal are separate.

The existing read-only pages, record JSON, full-page marketplace forms and legacy
htmx enhancement remain unchanged.

For an accepted POST only, the controller resolves the normal Thymeleaf view and
renders it once into Spring's `ContentCachingResponseWrapper`. Only a complete,
successful render appends the alert; the buffered bytes are then copied to the
response. A render exception or error status cannot append or expose partial HTML.
GET and rejected form rendering retain the ordinary MVC lifecycle. This does not
promise rollback when a client disconnects after an alert has committed.

POST source reads use a native Jackson `ObjectReader` that rejects missing creator
properties (including nullable ones), unknown keys, null primitive numbers and
scalar coercions. The fetched record is parsed once, then checked before rendering:
required strings/lists/row members, requested ID, per-list unique row IDs and the
numeric bounds in `bench/marketplace/records.mjs` (counts 0..1e9, signed minor units
-1e9..1e9, ratings 0..500). No extra HTTP read or source pass is added. API-backed
GET pages and JSON retain their existing mapper and serialization.

The fixture map remains parsed once at startup and reused by reads. Its parser now
uses the same strict Jackson settings: missing properties, unknown keys and scalar
coercions fail startup rather than being silently normalized. This is necessary
because missing nullable properties and coerced primitive types cannot be recovered
from the resulting typed record. Fixture POSTs still check the record's required
non-null members, ID, uniqueness and numeric invariants before rendering; healthy
fixture GET behavior is unchanged.

`mvn -B test` includes native validation/concurrent-session tests. Real HTTP,
isolation, concurrent writes, and JS/no-JS browser checks for the built image are
documented in `../fastapi/README.md`. They retain the same browser/request cookie
jar between each POST and its separate readback, with no reset/oracle endpoint.
`AlertsHttpTest` runs a real upstream and embedded Tomcat HTTP server: a malformed
`fields: [null]` record with a large title that previously failed inside Thymeleaf
must return 500 with unchanged readback for existing and fresh cookie jars. A valid
subsequent write must still append exactly once.
`../fastapi/alert-contract.test.mjs` additionally exercises the full malformed-record
matrix over real HTTP in both profile environments; setup is in that app's README.

## Unreleased

- Configure the matched marketplace source's native ten-second upstream deadline;
  map native header timeouts to 504 without claiming caller-disconnect propagation.

- Forward marketplace `traceparent` per native MVC request through explicit
  source arguments and request-local RestClient headers, including POST reads.

- Document the native MVC/RestClient page request-lifetime limit with real-socket
  probes, without changing runtime, adding a response heartbeat or inventing a
  timeout solely to satisfy the mixed workload gate.

- Validate complete marketplace POST source records with strict native Jackson
  parsing, requested-ID/unique-row checks and existing numeric contract bounds.
  Reject structurally unparseable fixtures at startup rather than losing evidence
  needed to validate later writes.

- Persist native servlet-session marketplace alerts with independent JSON readback,
  atomic appends and cross-site write rejection.
- Complete native template rendering before committing an accepted alert so a
  failed render cannot mutate the session store.

## Request-scoped Trace Propagation

Page/POST and JSON handlers capture the incoming W3C `traceparent` as an immutable
optional string. `MarketplaceSource.get` and `getForWrite` accept it explicitly;
their original one-argument overloads remain compatible. Only the individual
RestClient request receives the header, never the shared client's defaults.
There is no ambient current operation, exporter or extra fetch. Fixture reads
still bypass HTTP, and JSON parsing and worker settings are unchanged.

This is transparent forwarding, not a trace participant: missing headers stay
absent, and malformed headers pass through unchanged with no child span or
identity repair. The mixed runner retains invalid/orphan evidence instead of
attributing it to a newer operation.

`mvn -B test` includes `TraceContextHttpTest`, using embedded Tomcat and a real
upstream HTTP server. It overlaps distinct valid contexts, delays the first
fetch until a newer request completes, holds an upstream body, and covers JSON,
every locale's page and accepted POST/readback, invalid/missing headers,
subsequent untraced requests and fixture bypass. This is functional evidence,
not performance or lifetime qualification. The MVC lifetime limit below remains;
new source hashes require a later independent source audit, not a self-issued
positive receipt.

## Page Request Lifetime Limit

The representative remains Spring MVC/Thymeleaf on Tomcat with blocking RestClient
and the JDK HTTP request factory. [Spring documents that Servlet does not notify
an application when a remote client leaves](https://docs.spring.io/spring-framework/reference/web/webmvc/mvc-ann-async.html#webmvc-ann-async-disconnects)
before subsequent I/O discovers it. Registering an async listener or returning a
`Callable`/`WebAsyncTask` alone does not supply a pre-response disconnect signal.
Sending heartbeat HTML or committing a 200 before the real page exists would alter
the native page/error contract, not satisfy cancellation.

An interrupted [JDK HttpClient send attempts to cancel the exchange](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.html#send(java.net.http.HttpRequest,java.net.http.HttpResponse.BodyHandler)),
but this synchronous MVC request has no disconnect notification to trigger that
interruption while it is blocked upstream. No interruption/cancellation capability
is claimed merely from the client API's existence. A reactive WebFlux deployment
would be a different native stack; adding WebClient inside MVC would not remove
the Servlet notification limitation.

The real-socket probe in `../fastapi/page-lifetime.test.mjs` checks all locales with
both profile environment values.
It captures upstream counters before cleaning up failed probes. Pending work after
client abort fails the gate. Its twelve-second client guard expiring without a
native response also fails the gate and establishes only that observation window,
not absence of every possible later timeout. Default marketplace page and form
reads still have no explicit request/read deadline. The representative remains unqualified for the
caller-cancellation gate; eventual timeout cleanup is not disconnect propagation.

## Marketplace Upstream Deadline

Marketplace JSON uses a ten-second whole-read budget, the existing reference
production budget documented in the full-stack README. GET pages and POST reads
still use `JdkClientHttpRequestFactory.setReadTimeout` only under `PROFILE=matched`.
Redirects remain disabled and fixture reads bypass HTTP. Native parsing, write
validation and trace forwarding are unchanged.

Catalog uses the same ten-second budget only for `/api/catalog/{id}`, not
`/catalog/{id}`. Fixture reads bypass HTTP and deadline failures keep the
Catalog JSON route's 500 Problem Details response.

A native `ResourceAccessException` whose direct cause is `HttpTimeoutException`
becomes Spring's `ResponseStatusException` with status 504 and no exception reason.
Existing MVC error resolution handles pages/forms; the existing record JSON advice
retains its ProblemDetail response. Other HTTP, connection and parse errors are
not reclassified. This is conventional app-level mixed adaptation, not a new
global error mapper or admission to the legacy full-stack matched tier.

For JSON, a held-header timeout or a complete 200 or 404 response that misses
the budget produces 504 for Marketplace and 500 for Catalog. A stalled body
aborted before the read completes is 500, even if the headers arrived with 404. The
[local HTTP/1.1 control](transport-proof/README.md#mvc-json-response-completion)
holds the exact socket close for a stalled or short 404 as well as for an
upstream half-close before headers and other timeout cases, and checks that
neither route has started its answer. Each API-mode source constructs a pooled
classic HTTP/1.1 record client at startup, without retries, redirects or
authentication. A failure waits for its own exchange or timeout cancellation,
not other traffic on the client. This is not proof that a remote application
stopped, or that a caller disconnect propagates through MVC.

`MarketplaceDeadlineTest` uses real sockets and embedded Tomcat to check the
unchanged default page reads beyond ten seconds, matched healthy/fixture reads, exact native
header timeout cause and 504 status, all locales' page/JSON/POST deadline responses,
one fetch per request, upstream cancellation/pending zero, no timed-out alert write,
trace forwarding, and default-profile JSON rejection for held headers, partial
bodies and complete JSON in unfinished bodies. The Catalog control sends a complete
record but withholds the final HTTP body byte: the JSON route closes its one
upstream fetch at the deadline, while the HTML route waits for the rest and renders.
These are focused functional checks, not performance or whole-workload qualification.
Caller abort while synchronous MVC is blocked still has no pre-response disconnect
notification: the upstream may remain pending until the independent ten-second
deadline. The required 500 ms caller-cancellation observation still fails.

## Mixed-only WebFlux deployment

`Dockerfile.mixed` builds a separate WebFlux/Netty application for the localized
marketplace routes, record JSON and alert forms/readback. The upstream exchange and
body read belong to the request subscription. The ten-second whole-read deadline
returns 504 and cancels the exchange. Fresh default Mixed builds select this
image; the dedicated matched recipe still selects it with
`--build --profile matched --spring-deployment spring-webflux`.
The build, source audit and saved execution distinguish this
image from MVC/Tomcat. Other recipes still use `Dockerfile` and MVC/Tomcat.
Both profiles serve private dynamic responses and `/health/live`. Only the
matched profile enables the `HOSTS` allowlist, production header filter and gzip compression.

From this directory, build the candidate with `docker build -f Dockerfile.mixed .`.
Run `node --test mixed-http.test.mjs` with `SPRING_MIXED_IMAGE` set to its full
`sha256:` image ID. The HTTP tests cover all three locales, with an upstream
holding either headers or the rest of a partially sent body. A connected client
must stay pending until release; disconnect must close the one unfinished
upstream response within the Mixed cleanup window. The same test file runs the
campaign's bounded production precheck on both sources. These are functional
checks, not timing or whole-group evidence.
