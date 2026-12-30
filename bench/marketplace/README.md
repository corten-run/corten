# Marketplace v2: equivalent localization work

The [Localized Marketplace group](../workloads/README.md) measures localized HTML
and locale-neutral JSON. Its eight candidates are not a speed ranking. The wider
adapter inventory is available for CI parity checks, not a second measurement mode.
Candidates lacking the [bounded feature contract](nightly.md#framework-groups) are
excluded before timing. No framework, including Corten, gets unconditional admission.
An omitted adapter was not tested; an excluded candidate has capability evidence, not timing.
The JSON wrong-method probe uses POST, which the page form implements but the
read-only JSON route does not. It still requires a JSON 405 response; a method
implemented nowhere in an app may correctly return 501 and is not this test.

[Catalog](../catalog/README.md) isolates a strings-only page. Marketplace adds
request-time localization. Do not compare these as versions of the same workload.

## Results

Historical round r20 is the **first validated v2 production baseline**, measured on 2026-11-12 (UTC)
at `43550265076e378d2159a9ebc254cf9412a2355a` on one dedicated c-8 (Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz).
It is a saved measurement of that commit, not today's code or a baseline for the newer
workload-group campaign. There is no speed delta from r16, catalog c1/c2 or another workload.

Group `production`, feature profile `marketplace-production/v1`, native
`PROFILE=matched`, connection cap 1000. Corten and ASP.NET Core qualified in both sources
and passed every browser/content gate. Next.js, FastAPI, Express, Topcoat, Leptos were
probed and excluded, not timed. The report preserves each missing requirement and lists all
omitted adapters, which were not tested. These are measured adapter configurations, not claims
about what their frameworks could implement. Conditional GET/ETag and downstream readiness
are disclosed exceptions; logging remains native, not normalized.

See the [generated report](results/r20/report.md), [saved summary](results/r20/summary.json),
[exact measured commit](results/r20/commit.txt) and [archive checksum receipt](results/r20/archive-sha256.txt).
The [archived r20 files](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/marketplace/results/r20)
include the raw checks, logs and sample streams. The original archive itself is outside Git.

Each admitted adapter completed 8 profiles in 3 rotated passes: pages in
en-US, fr-FR, de-DE and locale-neutral JSON once per source/pass, using memory and uncached HTTP
sources. r20 used a 10s warmup and 15s phases (current rounds use 30s and 60s, below),
fixed load 150 req/s, then 64 and 256 users; identity encoding, one app core/1 GiB on CPU 1,
upstream CPUs 2-3, generator CPUs 4-7.
The saved runner interval was 73.34 minutes (2026-11-12T15:39:48.785Z to 2026-11-12T16:53:08.923Z),
not launch-to-deletion time. No request failures, dropped iterations or app stops were recorded.

All numbers are medians [min-max], not confidence intervals. Corten's memory-source app CPU is below 95%
in some closed-loop passes. No measured HTTP phase reached 80% upstream CPU; the highest phase average was 74.89% of one core.
The report identifies every affected profile/phase/pass; observed throughput is not proven
maximum capacity. These short windows do not establish small speed differences. Conditional
reads, downstream readiness, build cost, bytes, instructions and browser interactivity are not
measured by this load suite. Existing build/browser/byte/instruction tables remain historical
in [Performance](../../docs/performance.md#historical-measurements) and [fullstack](../fullstack/README.md).
This baseline is not the newer nine-group campaign and does not establish its readiness.

## Shared work

1. Every page app receives the same raw marketplace data and renders the same rows, images,
   initial offers, forms and styles. Corten's output is not the oracle: independently specified
   content and numeric cases define the required behavior.
2. Prices are USD minor units, counts are non-negative integers, and ratings are hundredths.
   Parse into the ecosystem's appropriate numeric types. The in-memory source may parse and
   construct typed records at startup; HTTP fetches and parses once per request. Both sources
   format displayed values during the page request, not while loading the fixture.
3. Select `en-US`, `fr-FR` or `de-DE` for each request, from the same explicit locale input
   in every adapter. The runner visits every locale, not letting a process-wide default
   accidentally pass an English-only test. The locale's number grouping, decimal separator,
   currency symbol placement and count plural form must match the contract. USD has exactly
   two fraction digits; ratings have at most one, rounded half away from zero.
4. Each app uses its ordinary localization APIs or an established library, plus its normal
   templates and JSON serializer. Reusing formatter objects and static translation catalogs is
   allowed. Caching formatted record values, serialized answers or rendered HTML is not. Typed
   parsers may skip unused upstream fields; there is no requirement to construct a generic DOM.
5. JSON remains machine-readable and identical across locales: numeric prices, ratings and
   counts, not locale-formatted strings. Display formatting is page work, not an artificial
   requirement added to the JSON route. `records.mjs` validates the exact application schema;
   the numeric conformance cases below are not that application schema.
6. Sort, filter, show-all, navigation and price-alert interactions must work with JavaScript
   enabled and disabled wherever the interaction is available without it.
7. Compare equivalent required behavior, not identical algorithms. Record middleware,
   compression, cache policy, limits
   and added libraries; do not silently remove Corten features or add expensive substitutes to
   another app to obtain a ranking.

The standalone Corten adapter does not modify the production marketplace example. All apps
use the full labels in `labels.json`; a localized price in an otherwise unverified page is
insufficient. See [the adapter contract](adapter.md) for routes, schema and every page section.

## Adapter libraries

These are the implementations used in this workload, not a framework feature ranking.
All use native templates/components and ordinary JSON serializers. Form submission is a
native POST with each framework's normal protections, not a timed interactive benchmark.

| Adapter | Request-time localization |
|---|---|
| Corten | Built-in `messages!`, money, decimal and plural APIs |
| Next.js, TanStack Start, React Router | `Intl.NumberFormat`, `Intl.PluralRules` |
| Nuxt, SvelteKit, Astro | `Intl.NumberFormat`, `Intl.PluralRules` |
| axum + Maud, Leptos, Topcoat | ICU4X decimal, experimental currency and plural libraries |
| ASP.NET Core | .NET `CultureInfo`/ICU number and currency formatting; MessageFormat plurals |
| Spring Boot | ICU4J number, currency and plural formatting |
| Phoenix | ex_cldr_numbers and CLDR cardinal plurals |
| Django | Babel number, currency and plural APIs |
| Rails | twitter_cldr number, currency and plural APIs |
| Laravel | PHP intl number/currency and message formatting |
| Gin | x/text numbers, bojanz/currency and go-i18n plurals |
| Drogon | ICU number, currency and plural APIs |

The Corten app is standalone under `corten/`; other adapters add v2 routes without replacing
their legacy marketplace or catalog routes. Formatter/catalog reuse is allowed; formatted
record, HTML and serialized-response caches are not. Dependency versions are recorded in
manifests/lockfiles and resolved image IDs, and should accompany published measurements.

Next.js uses Pages Router SSR here; Phoenix uses controller/HEEx and Laravel uses Blade,
not their legacy LiveView/Livewire examples. V2 result labels name these workload choices.

## Running

```sh
node bench/remote.mjs --group localized-marketplace
```

The launcher builds the group on one host from a clean commit. The gate checks
500 JSON records, 264 pages and twelve browser combinations per eligible source:
three locales, JavaScript on and off, desktop and mobile. An app must qualify for
both memory and HTTP and pass parity before load. Corten and at least one peer
must qualify. CI also checks individual adapters without collecting measurements.

Each pass runs the same four profiles: rotating pages and neutral JSON for each
source. The page load selects en-US, fr-FR and de-DE in order; the cold page
probe uses en-US. Every timed load request offers `Accept-Encoding: gzip, deflate, br, zstd`,
as current browsers do, without validators, and each app answers with the coding it chooses.
The load does not record which coding each answer used; feature qualification requires every
measured adapter to compress pages and JSON when asked for `br, gzip`. The cold probe asks for
identity encoding. Rounds before this change asked for identity encoding on every request; do
not compare their load rows with later ones.
Each profile starts a fresh app, records its first 200, warms up for 30 seconds,
then runs 60 seconds each at 150 requests/s and at 64 and 256 concurrent users.
The warmup and the 64-user and 256-user phases open their connections in Catalog's
[three-second lead-in](../catalog/README.md#connection-lead-in) first, which is not timed. Do not
compare those rows of rounds before the lead-in with later ones.
The app order rotates over three passes. Read the actual rate, windows and CPU
settings with the result.

A wrong content type on a 200, upstream error, inconsistent counters or incomplete
parity fails the run. A failed request, timeout or dropped iteration is an app
outcome, not a reason to retry. Throughput includes failures. An app stop ends
that profile, not the other profiles; report the missing passes as stopped, never
as zero. A two-pass row shows the lower value in each column; one pass has no range.

### Saved raw evidence

Use [the publisher](../results/README.md) on the downloaded directory. It reads
the current summary, not a log or a previously rendered table. Keep raw diagnostics
private. The four linked historical files above are documentation only.

### Convergence and soak passes

There is no separate convergence or soak run. The central 15% to 95% of Docker
samples supplies average CPU and memory. It does not prove warmup was sufficient
or throughput reached capacity.

Marketplace uses Catalog's bounded runner for its Git, Docker and check
commands. If one of those commands is stopped and a descendant holds its output
pipes open, the runner releases the pipes after the stop grace and reports a
failed command. Existing command deadlines, load settings and owned-container
cleanup still apply. The separate Docker stats sampler does not use this runner.

The browser gate observes native enhanced form transports without replacing them.
Livewire alert updates must identify the same-origin marketplace alert component,
item, locale, save call and submitted values. The complete rendered-page and
valid/invalid alert assertions still run, as do JavaScript-disabled plain forms.
LiveView alert saves retain their native WebSocket or long-poll transport. The gate
waits for the connected render before filling, matches the exact form, root and
reply references, and requires a successful POST acknowledgement and a reply from
the same session when polling. A POST acknowledgement or changed message alone
does not prove that save completed. Its continuing polls are not navigation:
the correlated save and rendered message precede the full-page assertions, without
requiring global network idle. Transport failures retain bounded diagnostics.
A JavaScript-disabled page runs no animation-frame or timer callbacks, so the gate's alert
message wait keeps its predicate (the first `.marketplace__message` has non-whitespace
`textContent`) but has Playwright re-evaluate it from outside the page, through a `:root`
locator, rather than an in-page poll that never ran again once it had seen the POST document
before its message.

`alert-probe-run.mjs IMAGE [ITERATIONS] [RESULTS_DIR] [--budget SECONDS] [--deadline SECONDS]` repeats the three
English phone alert cases without JavaScript against an image in both sources, laid out like
the gate. It uses the gate's own submission wait, then requires one document POST answered
200 without a redirect, that POST to be the last main-frame document request (a refresh or
redirect to a GET at the same URL fails), the full expected page and the exact message, and
keeps a bounded diagnostic (case, POST chain, document requests, ready state, message and
document tail) for each failure. Its containers and network carry the run's owner label and
are removed by the IDs their creation returned after confirming that label; a removal that
fails or an owner that cannot be confirmed fails the run, and `cleanup.json` records the
outcome. Catalog Contract uploads that record even when the run fails, so it names an ID only once
the run has it from its own create or has confirmed its owner label on it: an ID a listing
returned that is not confirmed as the run's is never named, a failure on it is recorded as a fixed
message, and what survived teardown is counted rather than listed. Failed Docker calls report the
operation and exit status when known, or a timeout/deadline, without the client's output.
The alert probe drains failed client output into private subprocess pipes and discards it; neither
the job log nor an uploaded file keeps it. After a failed marketplace gate, CI uses the image
inspection output to recognize a missing image, but records only the command and exit status
if inspection fails for another reason. These changes do not sanitize raw probe results,
browser diagnostics, or application logs collected successfully.
The app and upstream join the network by its ID. Extra `--label` keys may not be the
owner key `run.corten.marketplace.alert-probe` or a key in its dot-delimited namespace
(`run.corten.marketplace.alert-probe.*`); other keys, even with the same literal prefix, are
ordinary. A create that returns no ID, whatever its error (a daemon error can follow a create
the daemon already made), is looked for by a label of its own for up to 10 seconds at teardown,
each lookup cut to the time left; if nothing appears, its cleanup is reported unconfirmed and
the run fails, since Docker may still make it. A failed lookup is reported and does not stop
the sweep by the owner label, and a failed owner-label listing is reported and does not stop an
ID such a lookup found from being removed, or confirmed absent, by that ID. Before removing a container or network the runner looks it up by
its own ID: only an empty answer counts as already gone, and any other answer (another full ID)
leaves its removal unconfirmed and fails the teardown.
`--deadline` bounds the whole run: work stops starting two minutes before it, leaving that
time for the app logs, removal and `cleanup.json`. Catalog Contract runs it for React Router
at 10 iterations per source, including after a failed marketplace gate that built the image,
with a 240-second probe budget and an 840-second deadline inside the step's 15 minutes. It is
a functional check, not a measurement.

## Formatting conformance

`contract.mjs` provides numeric edge cases, the twenty-app inventory, an independent
ECMA-402/CLDR-based oracle and a formatting-capture validator. It is test tooling, never an
implementation helper for the apps. No app imports the oracle to produce measured answers.

```sh
node bench/marketplace/contract.mjs
node --test bench/marketplace/contract.test.mjs
```

The oracle checks zero and negative prices, grouping, small amounts, rating rounding, and
zero/one/two/large counts, including French's million-count plural form. Grouping/currency
spaces may be ordinary, no-break or narrow no-break spaces; no other punctuation, symbol,
digit, sign or word difference is hidden.
Investigate a semantic difference rather than broadening normalization until it passes.

A capture cannot prove where formatting ran. Before load, validate both sources, all locales,
changed numeric inputs, rendered row counts, JSON identity, errors and browser interactions;
inspect the adapters to establish request-time work. Use the same helpers for a real page and
its conformance cases. A fixture-specific shortcut is not permitted. The capture validator
always reports `readyForLoad: false`: no standalone formatting test certifies a full app.

## Before measuring

If the Next.js image fails to build, check `build-nextjs.log` first. Its locked
`npm ci` step logs package fetches and npm warnings/errors, including extraction
failures, without a full npm trace. The step sets npm's `fetch-timeout` to 60
seconds; the deadline for the whole install is 10 minutes (TERM, then KILL after
another 10 seconds if needed).
An install that ultimately fails is a setup failure, not a timing result.

Review request-time native localization and serializer paths, not just captured answers.
Missing support is a failed contract, not a fast row.
Use a clean measured commit and compare only equivalent inputs.
Validate the load generator, CPU placement, upstream headroom and concurrency range. A
low-utilization app's observed req/s is not its proven maximum; a busy upstream bounds the
end-to-end measurement. Keep those warnings alongside the table, not in a hidden footnote.
Take repeated passes, rotate execution order and report medians and ranges. Establish
repeatability before claiming a small difference. Preserve failures and partial artifacts,
but never promote them to a successful full baseline.

## Presentation

Lead with an application a reader can run, then separate four questions:

| Question | Evidence |
|---|---|
| How fast does it feel? | Phone load-to-interactive, navigation and form-update latency, bytes sent |
| What does serving it cost? | Whole-container CPU/request and CPU plus peak memory at the same fixed rate |
| How much can it handle? | Throughput at a stated latency and error limit, with saturation/headroom evidence |
| What does development cost? | Clean build, incremental build and development rebuild, with CPU and memory |

Show core catalog and full marketplace results separately. Do not combine them into a weighted
score or advertise the best ratio from either as overall framework speed. A CPU-normalized
number is useful but does not replace actual latency, capacity or fixed-rate measurements.
Compare loaded memory at the same rate as well as at each app's maximum throughput.
