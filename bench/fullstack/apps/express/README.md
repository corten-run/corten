# Express record JSON checks

The native `/api/catalog/:id` and `/api/marketplace/:id` routes serialize parsed records with
Express's `res.json`. Missing records, failed upstream reads and unsupported methods have JSON
error bodies. GET and Express's implicit HEAD remain available; other methods return 405 with
`Allow: GET, HEAD` without fetching. Responses use `Cache-Control: no-store`.
The error boundary follows Express's native case-insensitive route matching, including
malformed IDs on upper- and mixed-case aliases.

These JSON routes make one upstream HTTP(S) GET with Node's keep-alive Agent, without
redirecting or retrying a 421 on a reused socket. The benchmark's Catalog and Marketplace
record upstreams serve uncompressed JSON. These routes request identity encoding and accept
only no `Content-Encoding` header or a single `identity` value. They close coded or ambiguous
responses without reading the body, and parse only a complete successful identity response.
The ten-second whole-read deadline and caller disconnect
abort that same request and its reader. The matched profile's existing request timeout
still applies and returns JSON on these two routes. Page localization, native form APIs, legacy item routes
and the choice of default/matched production middleware are unchanged.

With the app's dependencies installed, run `node --test marketplace.test.mjs`. From the repository
root, build the normal image and run the focused socket checks:

```sh
docker build -t record-express bench/fullstack/apps/express
node bench/fullstack/apps/express/check-native.mjs record-express
```

The driver binds current sources read-only onto that dependency image and tests both production
profiles and both sources. It runs the shared `checkJsonApp` for all 500 records per payload,
checks errors/methods, stalls before headers and trickles the body, aborts actual in-flight
requests, observes upstream socket closure and checks recovery. Raw responses, source hashes,
image identity and a summary stay in ignored `tests/results/`; labeled containers are removed.
`--quick` skips only deadline/disconnect probes. This is focused correctness evidence, not a
native serialization audit receipt, clean-image provenance or load readiness.
`--regressions-only` runs the case-alias and complete/truncated upstream 404 probes.
Test containers have a
one-CPU, 1 GiB budget; Linux hosts receive an explicit host-gateway mapping.

The native source audit is still pending. Existing parsers do not enforce requested-record
identity, all workload numeric bounds or duplicate row IDs; the catalog parser also preserves
unknown fields.
Passing these HTTP checks does not resolve those limitations or qualify the adapter for load.

## Native alert persistence

In both profiles and with either record source, an accepted native
`POST /marketplace/:locale/:id` appends exactly one row to a process-local memory
store. `GET /api/alerts` independently reads it as an insertion-ordered JSON array
`[{"item_id":"item_1","email":"buyer@example.test","target_minor":1250}]`, with
`Cache-Control: no-store`. Missing/unknown cookies and fresh browser contexts read
`[]`; GET never initializes, clears or resets a store. Invalid forms, missing
records, unsupported locales and cross-site rejections do not append. Native Intl
price parsing, localized messages and form APIs remain in place. Decimal target
digits convert directly to an integer number of cents, bounded by
`Number.MAX_SAFE_INTEGER`, without a floating-point multiplication. Intl formats
the exact decimal string in the accepted message, including at that boundary. Legacy item
forms are not part of this store. No parity flag or new dependency is needed.

The first accepted POST issues `marketplace-alerts`, a server-generated 256-bit
random, host-only, HttpOnly, SameSite=Lax session cookie via Express's cookie API.
It is Secure on HTTPS; plain HTTP is supported for the local synthetic benchmark.
Unknown caller-selected tokens are replaced, never registered. Preserve this
cookie for subsequent POSTs and independent GETs. Establish it before concurrent
writes: two first POSTs without cookies create separate sessions. Page/record-JSON
GETs do not allocate alert sessions. Each append and read is synchronous within
Node's event loop. Repeated accepted POSTs append separate rows, not retry deduplication.
There is no reset/debug API. State survives reads, not process restarts, and is
retained for the process lifetime, not a durable or multi-instance session service.

`node --test marketplace.test.mjs` includes real HTTP POST/readback, all locales,
both profiles, rejection/non-mutation, independent clients and concurrent operations.

## Request lifetime

Marketplace page GETs and native form POSTs now pass a native AbortSignal to the
existing fetch and JSON body reader. The signal aborts on response disconnect,
the matched profile's `connect-timeout` event, or a ten-second page deadline in
the default profile. A deadline returns 504 in defaults or the existing 503 from
matched middleware, and actually cancels upstream work. Timers/listeners are
removed when the response finishes or closes. A disconnected or timed-out form
cannot append an alert after the fetch or the EJS render callback. Normal native
form, money, JSON and upstream-error contracts are unchanged.

For an unfinished native URL-encoded POST, the same deadline writes the timeout
response without waiting for the rest of the body. It ends the socket's write
side before destroying the incoming reader, preserving the complete response
instead of resetting a Windows socket at response `finish`. The native form
wrapper observes body-parser's synchronous pipe destination and restores the
request method immediately. Cancellation also unpipes and destroys that native
decompressor, which otherwise outlives a destroyed incoming request. Both the
plain and compressed raw-body readers must settle within the unchanged 500 ms
check. Cancelled callbacks cannot resume routing. Accepted encodings, parser
limits and matched middleware remain intact.

The [native socket checks](../../../marketplace/corten/README.md#request-lifetime)
exercise both profiles and all locales against the actual image, including
stalled bodies, real aborts, deadline status/cancellation and POST non-mutation.

## Matched Production

Only `PROFILE=matched` enforces the comma-separated `HOSTS` allowlist. Hostnames
are case-insensitive, permit request ports and a final DNS dot; `.example.test`
permits the apex and its subdomains, not sibling suffixes. Localhost, its
subdomains and IPv4/IPv6 loopback remain allowed. Configured entries may include
a port, but the policy matches hostnames, not ports. Invalid authorities and
unknown hosts receive 400, before routing or a source read. Forwarding headers
do not influence this policy. `GET /health/live` (and implicit HEAD) returns 200
without reading any source; nonexistent health paths still return 404. Existing
Helmet, compression, body/connection/header limits and default profile behavior
remain in place. The native HTTP test includes unavailable-source liveness,
negative health paths, unknown/suffix/malformed hosts and forwarding spoofing.

Behind a TLS-terminating proxy, set `MARKETPLACE_PUBLIC_ORIGIN` to the exact
public origin, including a non-default port. The proxy must preserve that
authority in `Host`. At that authority the app checks a form's `Origin` against
the configured origin and uses `Secure` for its alert session cookie when the
configured origin is HTTPS. Other authorities retain the direct request check.
`trust proxy` stays off; forwarding headers do not choose an allowed origin.

## Production Install

The production image installs the committed npm dependency lock with `npm ci`; the build
recipe uses the same command. Framework defaults and direct package pins are unchanged.

## Marketplace Trace Context

Marketplace page/form middleware captures its own incoming traceparent before
body parsing; the record-JSON handler captures it on entry. The existing native
fetch receives the immutable string as an optional argument, alongside its
unchanged AbortSignal. Valid W3C contexts become headers of that request only;
invalid/duplicate/zero-ID input adds no header. Known future-version fields are
down-versioned to 00. There is no shared default header, ambient current operation,
exporter, new fetch, parser or runtime setting. Catalog and legacy item source
clients are unchanged. The scoped native trace driver linked above exercises
overlap, delayed bodies/source starts, accepted forms and independent readback.
