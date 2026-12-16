# Marketplace v2

`GET` and form `POST /marketplace/{locale}/{id}` use Razor Pages. The separate
`GET` and `HEAD /api/marketplace/{id}` serialize the complete numeric record with System.Text.Json.
Locales are `en-US`, `fr-FR`, and `de-DE`; legacy routes are unchanged.

For JSON-compatible `Accept` headers, the catalog and marketplace JSON endpoints use native
Problem Details for missing records, unsupported methods and upstream failures, including in
the default profile. Native content negotiation can return a non-JSON error for a client
that requests only HTML. Page/form error
handling and the matched profile's additional production middleware remain separate. These
functional checks do not qualify a production workload or establish load performance.

`MARKETPLACE_SOURCE=fixture` loads `MARKETPLACE_FIXTURE_PATH` once at startup
(default `/fixtures/marketplace.json`). Otherwise each request reads one record
from `${API_BASE}/marketplace/records/{id}`, with redirects disabled and no cache.

Native ICU-backed `CultureInfo` formats numbers and USD using the Unicode `cu`
currency extension. MessageFormat 8 supplies CLDR plural selection, including French
million `many`. Formatting shares only static labels and culture data between requests.
Native currency spacing is made nonbreaking so amounts and symbols stay together.
Razor's normal antiforgery token protects form posts. Marketplace uses normal
full-page navigation while the existing htmx runtime remains loaded.

Hardening's TLS edge can set `MARKETPLACE_PUBLIC_ORIGIN=https://localhost:8080`
while sending plain HTTP upstream. For a marketplace form POST on that exact
authority (port included), the configured origin is required instead of the
upstream scheme; other authorities still use the request's scheme and Host,
so the direct `http://127.0.0.1:8080` preflight works. Forwarding headers do
not select the origin. Razor antiforgery, cross-site Fetch Metadata refusal,
and the matched profile's separate Host filter are unchanged.

Labels and CSS are byte-identical copies of `bench/marketplace/labels.json` and
`marketplace.css`. Run focused native checks from this directory:

```sh
dotnet test tests/Marketplace.Tests.csproj -c Release
```

These tests use VSTest with [xUnit v3 4.0.4](https://www.nuget.org/packages/xunit.v3.mtp-off/4.0.4)
and [its Visual Studio runner 4.0.2](https://www.nuget.org/packages/xunit.runner.visualstudio/4.0.2).
The tests parse rendered HTML with [AngleSharp 1.11.1](https://www.nuget.org/packages/AngleSharp/1.11.1).
These are test-project dependencies, not packages used by the published app.

## Request lifetime

Both marketplace Razor handlers and the marketplace JSON endpoint use ASP.NET's
native request-timeout middleware with a ten-second endpoint deadline, in both
profiles. They pass `HttpContext.RequestAborted` through the marketplace source's
header read and JSON body consumption. The marketplace HttpClient has no second
competing timer and does not drain cancelled bodies for connection reuse; abort
or deadline ends the actual upstream read rather than just producing a response.
Native timeout responses are 504: the Razor policy writes a text/plain body,
while JSON endpoints retain native Problem Details/status-code handling. An empty
untyped 504 is not sufficient mixed-contract evidence. Accepted form writes still
check the request token before committing. Antiforgery, native Problem Details negotiation,
money parsing and legacy item/catalog profile settings are unchanged.

The cross-app [socket checks](../../../marketplace/corten/README.md#request-lifetime)
cover both profiles, every locale, JSON, stalled headers/bodies, real client aborts,
native POST cancellation/deadline non-mutation and recovery using this app's image.

## Native alert persistence

In both profiles and with either record source, an accepted Razor form
`POST /marketplace/{locale}/{id}` appends exactly one row. `GET /api/alerts`
independently reads the process-local store as an insertion-ordered JSON array
`[{"item_id":"item_1","email":"buyer@example.test","target_minor":1250}]`, with
`Cache-Control: no-store`. No/unknown cookie and fresh browser contexts read `[]`.
GET never creates, resets or clears a store. Validation, missing records,
unsupported locales, antiforgery rejection and cross-site rejection do not append.
Accepted POSTs stage the native Razor page and layout before appending, then send
the rendered response. Upstream errors, render failures and cancellation before
commit never append. GETs and invalid forms retain the normal unbuffered path.
The Razor antiforgery token remains required even for direct HTTP test clients.
CultureInfo still parses the price and supplies localized validation. Stored minor
units use the displayed currency's half-away-from-zero rounding and native `Int128`
so even `decimal.MaxValue` remains accepted without overflowing during conversion.
System.Text.Json writes these as JSON integer numbers. Legacy item forms are outside this store.

The first accepted POST issues `marketplace-alerts` through ASP.NET's native
cookie API: a server-generated 256-bit random token, host-only, HttpOnly,
SameSite=Lax, Secure on HTTPS, and a browser-session lifetime. Plain HTTP supports
the local synthetic benchmark. Unknown caller-selected tokens are replaced, never
registered. Preserve the cookie for later POSTs and independent GETs, and establish
it before concurrent writes; two first cookie-less POSTs create separate sessions.
Page/record-JSON GETs do not initialize alert sessions. A singleton concurrent map
and per-session locks make appends and read snapshots atomic, without session
middleware on hot reads or a new dependency. Repeated accepted POSTs append separate
rows; there is no retry deduplication or reset/debug endpoint. Rows and sessions are
retained until process exit, not durable or shared between instances. No parity
flag is required. The native test suite covers POST/readback, all locales,
rejections, multiple clients and concurrent operations.
