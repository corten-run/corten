# Native full-stack browser journeys

`run.mjs` executes the `fullstack-browser` registry group in local Playwright Chromium
against real, immutable Docker images. It never renders an application page. The shared
`bench/workloads/browser.mjs` supplies the effective journey plan, not captured answers.
All ten candidates and all 24 source/locale/device/JS profiles remain in the saved matrix,
including unsupported, failed and not-run cells. No cloud, collector, nightly-state or
publishing integration is present.

## Run

Install the root tooling dependencies and Playwright Chromium using the repository's existing
setup, and the bench package's TypeScript parser with `npm --prefix bench ci`. Have `node:26.13.1-trixie-slim@sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067` available locally. `--build` builds the approved native
marketplace images using their existing Dockerfiles; alternatively `--targets` selects
already-built local images. Execution never implicitly pulls an application image.
Each native app gets one CPU, 1 GiB memory and
a fresh container/store per case. The independent numeric upstream gets one CPU and 256 MiB.
The browser runs on the host, outside that budget; these are development diagnostics, not
isolated performance measurements.
The runner passes the installed Chromium executable explicitly to the headless launch and
records that same executable. Playwright's default headless launch selects a different
binary, Headless Shell, whose renderer does not match the recorded Chromium executable.
On an uncovered-target refusal, the hosted Home fixture uses local row numbers to connect
each target's events and inventories. It reports discovery order and the existing omnibox
and opener observations, not target IDs or URLs. The refusal and replay rules are unchanged.

The [isolated campaign](../workloads/isolated/CAMPAIGN.md) adds `--isolated`. Its
delegated command cgroup places Chromium and the Node driver on logical CPUs 4-7;
Docker places the application on CPU 1 and the numeric upstream on CPUs 2-3, retaining
their one-CPU quotas and memory budgets. The supervised SSH apparatus uses CPU 0.
The runner refuses to start outside the required command cgroup and checks each timed
container's configured limits and effective cpuset before use. Saved campaign replay
requires independent kernel observations of those roles as well as the Docker receipts.
These are placement checks, not proof of an exclusive host, whole-stack parity or a
publishable result. Row 7 remains provisional.

The complete-group invocation needs no manually prepared targets or receipts:

```sh
node bench/fullstack-browser/run.mjs w1 --build --out bench/fullstack-browser/work/w1
```

Builds preserve the native implementation: the root-context marketplace Corten Dockerfile,
SvelteKit's marketplace Dockerfile, and each other contender's existing app Dockerfile.
They do not turn Blade into Livewire or remove Rails' Turbo opt-out. Each build automatically
records the actual checkout commit, dirty state and source snapshot, checks that the source
did not change during the build, saves the build log and runs the resolved immutable image.
Run-unique image tags never replace the existing marketplace/collector tags. Owned final
images are removed after execution; shared BuildKit caches are not pruned. A dirty build is
usable for diagnostics but cannot establish clean source provenance. These native image
builds use the existing specialized benchmark infrastructure, not workspace Rust validation.

For existing images or an independent native readback path, use a targets JSON with this shape:

```json
{
  "schema": "native-fullstack-browser-targets/v1",
  "targets": {
    "nextjs": { "image": "cb-marketplace-nextjs" },
    "rails": { "image": "cb-marketplace-rails" },
    "laravel": { "image": "cb-marketplace-laravel" }
  }
}
```

```sh
node --test bench/fullstack-browser/*.test.mjs
node bench/fullstack-browser/run.mjs w2 --targets bench/fullstack-browser/work/targets.json --out bench/fullstack-browser/work/w2
node bench/fullstack-browser/run.mjs w3 --build --out bench/fullstack-browser/work/w3 --apps nextjs --cases fixture-en-US-desktop-js,api-fr-FR-mobile-no-js
```

Apparatus cleanup fixtures await their real cleanup response body before retiring the root;
retirement is not a network-idle promise. The observer takes a fresh resource snapshot after
observing detachment, and still rejects an unowned in-flight request at that boundary.
A replacement document can commit before its HTML root exists. Cleanup reattempts that
resource snapshot only for the expected landing document and within the original deadline.
If the first snapshot of a script-disabled replacement has no scope, cleanup samples the
same landing document once at load, still within that deadline. An unavailable root or scope,
a changed document or another evaluation fault is not a zero count.
The ledger apparatus test retains full failed cleanup snapshots in `work/diagnostics/`.

The explicit development round is `wN`; official/nightly rounds are not accepted. Every
output directory must be new; missing parents are created. `--apps` and `--cases` bound
development execution, not group membership. Missing images are failed cells; unconfigured
or unselected cells stay not-run. No retry is applied to a browser action, failed form or
startup deadline. An unavailable/failed/incomplete qualification exits nonzero while retaining
the raw observations. The importable interface is `await run(args)` from `run.mjs`, where
`args` is the CLI argument array including the round. It returns the saved summary.

Group `qualificationPassed` is recomputed after cleanup and strict capture export: all ten
candidates and all 24 profiles must have qualified native evidence and matching passing
unchanged-oracle results, with clean matching image provenance and no run/cleanup failures.
Completing a selected subset, exporting unsupported captures or closing a browser context
does not qualify the group. `readyForLoad` remains false even if journey qualification passes.

SvelteKit's existing marketplace build fixes its request/CSRF origin to `127.0.0.1:8080`.
Its cases therefore publish on that loopback port, while other apps use random loopback ports.
A port collision is a failed start, not a reason to disable native CSRF checks or rewrite Origin.

## Observations

New summaries use `native-fullstack-browser/v2`; bounded historical inline v1 summaries
remain read-only diagnostics, never upgraded qualification. The summary retains the complete effective
`browser-journey-plan/v1`, settings, exact fixture hash, immutable image IDs/digests,
source-commit labels (or explicitly unavailable), runner-file hashes, checkout commit/dirty
state, Chromium executable hash/version, Playwright version, and container identity and
restart checks before/after each journey. An image tag is resolved once; execution uses its
immutable ID. A tag alone never establishes which source built it. Clean matching
`run.corten.marketplace.commit`/`.dirty` or `run.corten.browser.commit`/`.dirty` labels
are necessary for image/source correspondence, not proof of native feature parity.

All ten contenders and 24 profiles remain in the summary, including failed, unsupported
and not-run outcomes. Each observed cell's `evidence` is a bound root in the sealed
[structured record store](NATIVE-V2.md#structured-records), not a second inline copy of
its observations. Steps, lifecycle/retirement/harness-close journals, upstream snapshots,
raw failures and independent response receipts are losslessly retained. Replay hydrates
one cell at a time, verifies every referenced page, and recomputes the original canonical
raw-case hashes incrementally. Neither a whole app's raw cells nor the entire run are
serialized as one string. Native binary/source/tool blobs keep their exact byte hashes.

Each step retains its dispatched action, independently extracted visible page, form binding
discovered before submission, request method/public path/query/transport/status/input,
component IDs, page errors, failed/unfinished requests, upstream start/completion/cancellation
events, readback and failures. Full request bodies, cookies, headers and transport secrets
are not saved. Only `email` and `target_price` are extracted from submitted bodies, using
platform URL-encoded/multipart parsing or observed Livewire snapshots/updates. External-origin
browser traffic is blocked, not replaced with local code; any resulting request failure is
retained as a failure. CSRF fields and session state stay native and in memory.
Semantic DOM polling runs on the host, without eval or CSP changes. Document replacement
while sampling is retained in `observerTransitions`; only read-only observation continues,
within the original action deadline. Actions and forms are never redispatched.

Livewire input normalization binds the named HTML fields to their actual `wire:model` values
and enclosing component ID before dispatch. It does not assume that `target_price` is the
native state-property name. An absolute update URI is reduced to a pathname only when its
origin matches the document. Next's custom React enhancement is discovered from the mounted
form's real `onSubmit`, owning fiber props and containing component function before dispatch.
`bindings.mjs` uses the bench package's TypeScript parser (`bench/package.json`) through `bench/typescript.mjs`, which
stops at import with the `npm --prefix bench ci` instruction when that install is absent, to resolve only a single supported
native POST expression, without invoking that function or evaluating its source. Unresolved,
shadowed, cross-origin or mismatched bindings remain failures. A sent POST is not used to invent
a positive binding. Function text and sampled props alone do not prove imported helper effects.

The Next observation additionally requires `native-binding-code/v1`: exact public emitted script
bytes extracted from the stopped immutable image, with image/source identity and content hashes.
`binding-image.mjs` only copies those bytes; it does not execute an image or rebuild its code.
`binding-links.mjs` records CDP function locations, exact executed-script correspondence and
descriptor-only native lexical edges. Arbitrary getters, proxies, bound functions, foreign/evaluated
scripts and unavailable links remain unknown. The emitted static export getter is resolved by
its exact body, native scope descriptors and own data field without invoking it. Candidate/helper functions are never called by
discovery. Harness-authored reference equality compares identities. Array allocation checks also
use the document-start native descriptor intrinsic, without invoking an application accessor.
The array constructor, species getter, iterator and iterator completion chain must retain their
native identities; checking `slice` alone cannot prove allocation/destructuring effects. Every supported transport intrinsic used by the mounted
handler must resolve through its actual lexical scope to the captured native intrinsic, not an
imported same-name function.

`binding-effects.mjs` checks the linked component's declarations and entire render expression,
including all prop/child siblings, operands, branches and invoked local callbacks. Calls must
resolve to artifact bodies or document-start identity-checked platform operations. Imported
function edges must also match the emitted import/export declaration. There are no app-helper
name or caller-supplied purity exceptions. Borrowed data needs plain own descriptors; writes,
retention through unmodeled calls, unknown coercions/getters and escaping render callbacks block
the proof. Array callbacks are checked against observed data; `filter`/`map`/`slice` create fresh
results, and `sort` requires a fresh receiver on every relevant path. The limited cache/Intl/
URLSearchParams value construction needed by the emitted repository Next control is modeled;
arbitrary JavaScript, bundler loaders and framework internals are not inferred pure.

The production Next slice recognizes only the emitted static Turbopack registration/import
grammar. Dependency initializers are closed transitively, including duplicate emitted module
definitions. Reviewed React JSX/scalar-hook and framework-initialization contracts are bound to
exact containing-factory and callable hashes in `binding-modules.mjs`, not module numbers,
function names, framework version strings or caller flags. Changed or unknown bodies reject.
An initialization contract does not authorize arbitrary exported calls with application data.
JSX accepts host/Fragment construction with plain props and scalar key/ref only.

The native pending-submit preflight is limited to scalar state dispatch and an owned boolean
ref guard/write. CDP links each handler binding to the owning fiber's actual hook slot; state
dispatchers must have the exact native bound fiber/queue and source-bound dispatcher/reducer,
including the exact emitted dependency closure rather than unchanged entry-function text alone.
The live ref must be a writable own data field. Prefixes are checked in execution order, so an
already-set guard cannot be treated as an unconditional POST. Hook aliases, missing identities,
unsupported actions and unproved callbacks do not gain authority from their spelling.

Dispatch proof also checks argument evaluation, not just statements before `fetch`. It accepts
exactly URL plus a plain options object with one POST method and an optional modeled body;
extra arguments, unknown option names, getters/spreads/duplicates, calls, awaits and object
coercions outside the closed grammar reject. Supported bodies are scalar values, native
FormData and native URLSearchParams with fully checked scalar record fields. FormData locals
are tracked by lexical declaration, and `get` requires its document-start native identity plus
an independently inventoried string-valued form control. File/custom/unknown fields cannot be
assumed scalar. No option expression is executed to prove it benign.
Native FormData construction also requires a bounded CDP absence inventory for synchronous
`formdata` callbacks throughout the document tree and Window, including event-handler properties.
Custom elements, customized built-ins and application shadow roots in associated controls are
unsupported. A present callback stays unknown; constructors are not executed to test purity.
Missing native construction evidence also rejects source-only FormData discovery. The native
prefix/search-record and direct-body positives remain explicit Chromium controls.

Native array capture requires a bounded own numeric length and every own data index exactly
once. Leading, interior, trailing and all-hole arrays reject before effect analysis; absent
indexes are never inferred from a hole-skipping iterator or silently lost during serialization.
Numeric reads additionally require an own, known-position element. Out-of-range reads reject,
including after exact slices or filters. Indexed reads from uncertain filtered/sorted alternatives
reject rather than substituting the first possible element or consulting an inherited getter.
Plain-object reads likewise require an own field on every modeled path; a prototype's unchanged
property-name inventory is not an accessor-purity proof. Map/filter callbacks receive the actual
abstract traversed array as argument three, so caching that receiver cannot hide borrowed records
behind a missing-argument/null approximation. Unknown reads and borrowed retention stay unsupported.
Render parameter initializers are unsupported; an explicitly supplied undefined cannot silently
disable a native default. Destructuring defaults require a definitely supplied non-null own value.
The bounded environment model does not implement mutable lexical cells: captured local names
that are assigned, writes to outer bindings, and assignments inside copied conditional-expression
or standalone-block scopes reject rather than reusing a stale snapshot. Immutable scalar closures
remain supported. Each modeled scope reserves its declaration names before evaluation; a closure
snapshot cannot fall through a later local `let`, `const` or destructuring initialization to a
same-named outer value. Reading that uninitialized snapshot rejects rather than inferring a live
lexical cell. Shadow declarations in joined conditional branches also reject; standalone block-local
shadows remain supported. Native controls retain and mutate the actual record before calling the
captured handler, independently of whether static discovery succeeds.
The portable JSX-adapter helper control uses the committed pre-hook page snapshot in
`test-fixtures/marketplace-page.snapshot.tsx`, not a transformed current production page.
It still imports the repository's actual helper source and checks renamed/effectful substitutions.
The adapter does not gain React hook authority; the explicit unchanged-image production control
separately exercises the real React mount, hook identities and guarded native submit handler.

The raw summary embeds artifacts and each positive binding retains its native links and effect
derivation. Capture projection and saved validation recompute the proof, including image/source
identity, rather than trusting `proved` or a stored endpoint. Native replay requires the
complete mandatory intrinsic inventory, per-binding identity edges, a same-realm object anchor,
script realm/origin correspondence and canonical emitted function locations. Deleting identity
observations or relabeling realms/locations cannot retain a positive receipt. All browser `.mjs`
producer/checker files enter the existing runner-file source closure automatically. Missing historical receipts
remain unqualified and saved evidence is not rewritten. Unknown production-bundle effects stay
explicit blockers; the apparatus ESM/JSX adapter is not a React runtime purity contract.
Structural effect replay alone cannot qualify a write. `binding-window.mjs` additionally requires
each proof's capture ID and host/native-clock interval to match one pre-dispatch lifecycle journal
receipt, the current case instance/action, independently observed mounted form backend-node ID,
instrumentation realm/scope and native unique execution context/frame/browser target. The capture
rechecks realm/scope and mounted form identity after its descriptor reads. A matching native POST
must occur in that frame/loader between dispatch start and the action's DOM/resource observation.
Missing, duplicate, stale or transplanted
receipts reject in both strict projection and saved replay. Earlier intact proofs cannot attest a
later guarded action. These are bounded observations, not independent source authentication or
a guarantee about unobserved future state; existing qualification blockers are unchanged.
Saved chronology admits binding-clock phases only through their unique case/action window,
journal receipt and native initial/terminal clock envelope, including incomplete diagnostics that
never proved an enhancement. Unknown, orphaned, duplicate or contradictory phases remain invalid.
Every native sample must also admit one common monotonic-clock offset inside its own host
round-trip. Merely transplanting a timestamp within the outer native envelope is insufficient.
Browser context boundaries and independent store and mutation readbacks use the same
monotonic clock mapped to epoch milliseconds. Replay still refuses reads outside their context.
The native-journal saved regression remains blocked for its explicitly uncollected semantic/source/
response/cleanup proof; admitting its clock receipts does not qualify that diagnostic.
Handler parameters participate in lexical shadow checks. Prop reassignment (including property
and destructuring writes), intervening function scopes, conditional/unreachable or uncalled
nested fetches, duplicate method properties and option spreads are unsupported, not inferred POSTs.
Object references retained by component-scope initializers, assignments, closures or class fields
are also unsupported, even when the alias is only mutated inside the submit handler. Discovery
does not substitute the sampled prop ID after that reference has escaped. Unrelated lexically
shadowed objects are not treated as aliases of the component prop.
The owning component must have a block body containing `let`/`const` declarations, optional empty
statements, then one terminal render return. That return has an expression grammar, not just
a statement-kind check: sequences, assignments, updates, deletes, awaits, tags and unmodelled
expressions are unsupported. The mounted handler must be a direct declaration, direct return,
or direct `onSubmit` property in that return. Handler values cannot pass through aliases,
captures or opaque factories, either as function literals or via a declaration's references.
An `onSubmit` property is supported only in a linked, effect-checked host `form` constructor
with plain, unique static props (no spreads or computed keys), connected to the terminal return
through literal props/children and effect-checked constructors. Every sibling is checked too,
not only that ancestor path. Arbitrary props factories are unsupported. This limited JSX source
grammar is not a general render-function or factory interpreter. Syntax-only regression controls
can resolve local pure constructors, but production observation never uses that path as evidence.
Standalone calls, branches, loops and other executable component statements remain unsupported.

A prop-object field read is distinct from invoking that field with the prop as receiver.
Calls, optional/computed calls, constructors and tags on the sampled prop/record object are
unsupported regardless of the field name; parentheses do not turn invocation into a pure read.
This also applies outside the handler, including declaration initializers and the terminal return.

Before the native fetch, only empty statements, modeled scalar `let`/`const` declarations, native
`event.preventDefault()` and `new FormData(event.currentTarget)` declarations are supported.
Event receivers must resolve to the handler parameter, not just share its spelling; lexical
shadows and pre-fetch assignments cannot substitute another value. `var`, `using` and
`await using` are unsupported in component declarations and on the pre-fetch path, including
the fetch-containing declaration list. Earlier declarations in the same list are checked too.
Unknown helper calls,
alias writes, getter reads, parameter defaults, awaits, comma expressions and fetch wrappers
are not assumed harmless. The existing URL evaluator, lexical checks and exact request
comparison still apply. These are syntax/effect boundaries, not method-name exceptions or an
attempt to interpret arbitrary component code. A render helper's existence does not prove
that an unknown pre-fetch handler operation is pure.

For API-source actions that issue native marketplace requests, a completed upstream request is
not enough: a phase must contain a successful HTTP 200 read for that action's requested record.
The missing-record action is exempt from the successful-read requirement. A 404, cancellation
or successful read of another record remains in the raw counts but cannot satisfy the action.
Journey checks, final capture projection and saved verification recompute this binding from raw
phase receipts. Conservation-only `reconcileUpstream` callers without action observations do not
certify request-time record reads.

Listener bookkeeping checks native `signal.aborted` before reusing a registration and when
counting resources. It does not rely solely on delivery of an `abort` event: an earlier native
listener may stop that event while the platform still removes the signaled listener. Reusing
the callback must create a fresh binding with the new registration's own `once` semantics.

`node --test bench/fullstack-browser/row7.test.mjs` provides bounded Chromium regression controls
for suppressed abort delivery, requested/wrong/missing record reads across all eleven phases,
mounted React parameter shadowing, component-alias/container/return-factory/receiver escapes and
native socket receipt mutations. The closed-grammar controls compare Node and Chromium errors
and HTTP receipts for event shadows/resource declarations; a real native submit capture listener
also demonstrates the terminal props-factory escape independently of discovery.
`binding-effects.test.mjs` serves actual emitted repository component/helper ESM modules and
checks their CDP-linked native POST, renamed-safe helper, effectful substitution, sibling effects,
initializer/callback retention and altered proof bytes/locations. The source-only Next controls
still execute the actual submit function but now require rejection without emitted provenance.
The test-only JSX/runtime adapter is not a compiled Next deployment or new contender evidence.
`BINDING_NEXT_IMAGE=<immutable image id> node --test bench/fullstack-browser/binding-production.test.mjs`
is the opt-in bounded production-image control. Its unchanged case extracts actual image bytes,
loads the real Next page, requires native discovery/replay and clicks its native submit button.
It checks again after the actual response changes component state. Intercepted emitted-bundle
negative/rename controls carry separate synthetic identities, never image qualification; they
retain the real React mount and compare actual HTTP requests for sibling/initializer/callback
retention and helper/dependency substitution. These are apparatus tests, not new contender
evidence; historical saved observations are not rewritten.
Set `BINDING_NEXT_ORDINARY_ONLY=1` for just the unchanged production positive and its built-in
replay/live-guard checks; the default still runs every existing bundle control. The ordinary
test's child names are not independently selectable through a parent-matching Node test filter.
`binding-dispatch.test.mjs` supplies local argument/descriptor grammar controls, while the focused
native-dispatch test in `binding-effects.test.mjs` confirms unknown option work is never executed
by discovery, real argument failures prevent HTTP dispatch, and sparse native props reject.
`binding-window.test.mjs` supplies receipt-only chronology/identity mutation controls, not a
fabricated qualification capture. The ordinary production test also requires action-bound replay
and rejects an intact earlier proof transplanted to the actual live guarded/no-POST action.

The initial response is parsed again in a separate script-disabled browser context from its
actual response bytes. This is independent SSR extraction, not a reference renderer. That
parser blocks resources and does not certify CSS parity. Initial and post-action DOM are
compared offline with the existing marketplace oracle. Controls/links dispatch through the
native app. Initial/reset/missing/return are address navigations; the linked journey step
clicks the actual contents link, filtering/sorting submit native GET forms, show-all clicks
the native link, and writes click the discovered POST form. Only HTML email validation is
disabled for the invalid-email server-validation case, as in the existing marketplace gate.

Desktop is 1440x1000, no throttling. Mobile is 390x844, 4x CPU slowdown, 150 ms RTT,
1.6 Mbps download and 750 Kbps upload (the historical profile's binary-unit convention).
Both block service workers and disable cache, including across the journey. Readiness means
visible/enabled native controls after load, not an app-supplied hydration timestamp. Recorded
action times are host-observed dispatch/first semantic DOM change/settled upper bounds,
including automation overhead; settled observations include Chromium's 500 ms network-idle
interval. The initial JS snapshot for TanStack Start and React Router also waits within
the action deadline for their existing hydration marker so input writes during the commit
cannot race the DOM read. The marker is neither timed separately nor accepted as proof of
readiness, DOM contents, or cleanup. Arrival starts at `about:blank`, not the historical cross-site start profile;
COOP process switching is not controlled. These are not precise paint or hydration measurements.
Request byte observations
include HTML/CSS/JS/WASM/data, encoded body sizes, decoded body lengths and Playwright's
HTTP header-size estimates, not TLS/link-layer bytes. Failures retain null/unavailable sizes,
not invented zeroes. No throughput or framework speed ranking is produced.

JS-disabled script preloads use the existing native gate's strict intentional-disable
classification only when the observed preload matches and no native CSP is present.
The original failure and unavailable byte counts remain recorded. Other request failures,
including real CSP failures and JS-enabled failures, still fail the action.

## Qualification Gaps

### Saved Validation

`verify.mjs` is the standalone, strict read-only replay entry point:

```sh
node bench/fullstack-browser/verify.mjs --folder bench/fullstack-browser/work/w1 --round w1 --commit <full-40-character-commit>
```

The equivalent API is `validateSaved({ folder, round, commit })` from `verify.mjs`.
Relative folders resolve against the repository containing the validator, not the caller's
working directory; absolute local folders may be relocated. The explicit commit must match
the saved producer commit. No Browser, Docker, Git, remote service or installed browser
package is required. Git replacement/graft configuration cannot affect replay because no
Git query runs. On Windows, the stock PowerShell file-attribute reader checks each entry
for reparse points as it lists a directory, rechecking directories before descending.
Saved paths are not interpreted as code. Recorded external paths are never opened.

Replay checks all ten candidates, all 24 current profiles and all ten native capture files,
canonical producer JSON, fixture/plan/settings/options, dirty and image/build provenance,
raw-case/capture hashes and manifest correspondence. Native replay reuses the validated
canonical summary and keeps each sealed cell record bound to its exact manifest root.
It re-derives native DOM/request, resource retirement, no-JS/platform lifecycle and final
browser/upstream conservation using the current proof functions and unchanged strict oracle. Stored derived summaries must
match exactly. Independent SSR parser status, response hash and public path/query must
agree with an unambiguous native browser document response. Replay decodes the typed DOM
transcripts retained for each step and checks them against the saved row even when it cannot
link them to a native document.
Missing receipts or ambiguous document identities remain blocked; malformed fields,
conflicting receipts and unread evidence blobs are invalid.
Supplied action/readiness durations must be finite, nonnegative and chronologically
consistent. The final browser ledger boundary must follow the retained action, resource,
readiness, lifecycle, cleanup and upstream terminal observations. Action durations use the
producer's later dispatch clock, so action-start plus duration is a lower bound, not an
invented exact dispatch timestamp. Missing timings do not become zero observations.
Every initial, write, rejection and other-session readback is checked for successful HTTP
status, a separate native store endpoint fixed per target/round, unique observer identity
and canonical store fields. Provided case/round/source identities must agree. A retained
failed HTTP read remains failed diagnostics, not a malformed success or an empty store.
Missing read receipts and unauthenticated endpoint/context/source bindings stay blocked.
Host-clock checks cover actual pre-baseline, target inventory, context/realm, parser and URL
identity, retirement probe, cleanup, observer-failure and upstream sample receipts, not only
declared boundaries. Dependencies and journey/cleanup/terminal phases must be ordered.
CDP timestamps and upstream server clocks are never compared with the host clock.
Post-harness journals must preserve the native prefix; their later close receipts are not
charged to the pre-harness final browser boundary and cannot supply native cleanup proof.
Links (including junctions, ancestors and hard links), network/device/ADS or
traversal paths, non-regular files, extra/missing files and changing evidence are refused.
File inventory still stops at 256 MiB/file and 1 GiB total, before blob contents are
read. Canonical JSON parsing is bounded to 32 MiB, including outer summary/capture files;
historical oversized inline summaries are rejected rather than allocated or rewritten.
Structured pages additionally bound decoding work and expansion as described in the
[storage contract](NATIVE-V2.md#structured-records). File seals are hashed in bounded chunks.

The explicit large storage regression generates the complete current matrix incrementally:

```sh
BROWSER_RECORD_MATRIX_CONTROL=1 node --max-old-space-size=256 --test bench/fullstack-browser/large-records.test.mjs
```

Run it in a memory-bounded Linux environment. It exercises the production summary-save,
cell-retention, record replay and strict export paths, with canonical logical cell bytes
above the predecessor's string, file and aggregate limits. The safe predecessor red is
the measured retained-inline byte/code-unit lower bound, not an attempted giant allocation.
Every generated occurrence and failed/unsupported outcome is checked by independent raw
hashes. This is a storage control, not native execution, benchmark timing or readiness proof.

`outcome: "invalid"` (CLI exit 2) means malformed, inconsistent or stale derived evidence.
`outcome: "blocked"` (exit 1) means structurally consistent diagnostics with missing or
failed qualification proof. A historical journal missing new receipts remains unknown;
its old positive summaries are stale, not grandfathered. Replay never rewrites historical
captures or updates their hashes. Tests may recompute summaries only in disposable copies.

Both legacy outcomes keep `qualificationPassed` and `readyForLoad` false. Legacy producers do not
bundle independently authenticated source/commit receipts, raw process/configuration and
isolation inspections, complete worker-network ownership or native app server-peer closure.
Boolean coverage flags, a context close and unknown worker counts cannot replace those
receipts. Runner source hashes are compared with local current sources, not authenticated
as belonging to a Git commit. Browser binaries, response bytes and custom targets are not
bundled for independent rehashing; build-log authenticity is not recorded. Absent proof stays blocked.
The legacy validator has no positive qualification path. It does not repair a producer,
qualify a historical run or authorize load. Keep a saved folder immutable while replaying;
identity/metadata checks detect changes but cannot lock out a hostile concurrent writer.

When the Corten runtime digest changes, recheck the native History Entry listener site
alongside the document and hover sites. The replay test reads that site from the shipped
bundle; only a listener on the exact live entry at the pinned site is accepted.

### Native v2 Integration

New runs retain the reviewed [v2 leaf evidence](NATIVE-V2.md) and use awaitable saved replay.
Canonical fixed local Git bytes are bound to every actual execution input before and after
the run, including imported helpers outside the leaf's narrower browser inventory. The broad
source inventory comes from the existing isolated source-binding API, not an inferred import
graph. Its clean-current-HEAD requirement is deliberate: historical evidence is not upgraded.
Exact installed Node/Chromium and locked tool package bytes are retained before/after, with
the lock matched to canonical source. Builds consume retained immutable context archives;
their acknowledged original image IDs and context digests must match the observed image.
Labels alone do not provide this build proof.

Owned Docker create/build IDs are registered before inspect, so a lost readback cannot lose
cleanup ownership. A full original container ID returned by a failed or interrupted create also
remains owned; the failed exit is retained, never promoted to success or a no-ID rejection.
Artifacts stay stopped. The execution ledger retains command acknowledgements,
pre-removal participant observations, actual `rm -f -v` acknowledgements and final ALL/OWNED
inventories. Parser, mutation and application contexts separately retain creation, native close
event, close completion and enumerated absence; browser disconnection is required too. A blocked
execution result never produces a verified host subject. Docker configuration is not OS proof.
Every observed journey also binds its original container/image/start identity and browser window
to the replayed application participant, within the retained producer execution interval.
The fixed case determines the workload source: every retained application participant snapshot's
actual `MARKETPLACE_SOURCE`, journey provenance, context and independent readback must agree with
it. Matching saved claims cannot override that source; missing source evidence blocks completion
and cannot produce a verified host subject.

V2 distinguishes selected-slice completeness, all-registry attempt completeness, strict
qualification and apparatus cleanup. Failed build/create/start prerequisites can explain an
unrun journey only through exact app/case-bound acknowledged native commands and required terminal
receipts; exceptions and saved reason strings cannot. Unverified image source cannot qualify an
application, even when its failed prerequisite is completely witnessed. Unknown response extraction,
workers, long-lived peers and missing observation windows remain proof-missing, not failed targets.
Only continuous native network observation plus proved worker absence can derive an empty long-lived
peer population; completed ordinary HTTP keepalive is not such a peer. Peer-present cells stay blocked
without matched pre-teardown peer receipts. No worker collector is added.

Live, independent parser and missing-item DOM observations use the installed fixed browser
projection API. Each typed read binds its unique observer, action/context, native resource scope,
bounded read interval and originating document response. The response is reconciled with native
frame/loader/dispatch/terminal observations; a live read is not claimed to reproduce earlier HTML.
The installed leaf also checks its complete native boundary against the caller's independently
derived current frame/loader pair; an internally consistent foreign boundary is not enough.
An independent script-disabled parser retains its own native commit, unique default context,
realm/scope association and before/after resource checkpoints. Its frame is distinct from the
application's, while its input remains bound separately to the original response bytes. Missing
parser linkage stays unqualified. Neither caller nor adapter decodes the opaque leaf boundary.
The primary origin is the actual CDP document dispatch/redirect hop, frame and loader, namespaced
by an explicitly observer-assigned session UUID and the actual native target ID. The UUID is not
claimed to be a protocol session ID. Replay derives each opaque origin ID from those native
receipts and checks response, terminal, commit, realm/context lifetime and pre-read body window.
Repeated identical URL/body/Date responses therefore retain distinct native origins without
inventing a Playwright request bijection. Date hashes are optional consistency evidence, not IDs.
The separately observed Playwright ledger must conserve the full native HTTP request multiset:
complete-URL hash, public path, method, resource type, status, completion/failure, body hash/length
and multiplicity. Redirects and aborts remain accounted for; conservation never excuses a failure
under the unchanged strict parity gate. Missing, extra or substituted rows remain unproved.
Independent network-stack dispatch receipts must also conserve every native chain/hop and its
bounded clock identity; deleting both ordinary ledgers cannot excuse an orphan stack receipt.
Bounded CDP response reads retain only byte hash/length and optional Date-header hash. The body
string and decoded bytes each have a 16 MiB limit, with at most four unsettled protocol reads and a bounded
1024-entry queue; each observation has 1000 ms including queue time. Expiry does not release an
unsettled protocol read's slot; actual settlement or session close releases it. A closed session
starts no further reads. Queued observations expire without dispatch when capacity stays
unavailable; drain waits for observation deadlines, not indefinitely for transport settlement.
Late results supply no proof. Only the latest document's
bytes remain in memory for one independent parser consumption. No raw body is saved or logged.
Missing/failed reads, exceeded bounds and unsupported responses remain unproved. Retained
projection bytes with missing linkage are conserved but cannot attest their saved semantic model.
Independent parser contexts retain their actual script-disabled configuration. Missing/ambiguous
linkage or incomplete/privacy-filtered extraction remains proof-missing, not an observed target
failure. Native v2 never falls back to body/error text or original secret-bearing HTML. The strict
page, form, request, status and retirement checks are unchanged. A command-prerequisite control
is not production qualification.
The typed DOM scan recognizes one canonical same-origin production script from the Laravel app's
  locked [Livewire 4.4.11 source](https://github.com/livewire/livewire/tree/53f6c77b796cd7eb310300875afa877cfdf86bf5).
  The Laravel image checks that release's original bundle before replacing it with the
  hash-checked result of the [Livewire retirement patch](../fullstack/apps/laravel/livewire-retirement.patch)
  and the [Alpine focus guard](../fullstack/apps/laravel/alpine-focus-retirement.patch) against its locked dependency.
  The public version query uses the rebuilt script's digest prefix, and the script, module and
  update URLs must use the same installation prefix. The typed transcript
does not record these attributes; the script's credential field is checked for reflection, never
retained. Other URLs still go through the existing guard. This is not script or endpoint
attestation. The scan does not change navigation or network accounting; a new Livewire
dependency changes the build inputs for future runs.
Replay older captures with their measured checkout and its exact accepted marker.
Derived host subjects carry Node/browser identities and the actual replayed lock SHA, matched to
the immutable canonical source. Missing or altered lock evidence cannot supply an OS handoff.
The v2 CLI returns the replayed qualification's expected exit, exactly 0 or 1. Load readiness stays false.

Portable replay checks run with `node --test --test-skip-pattern="^retained real w28 "
bench/fullstack-browser/verify.test.mjs`; only the optional historical w28 capture is excluded.
The opt-in native caller apparatus control uses an already installed immutable Node image via
`NATIVE_CALLER_IMAGE` and `node --test --test-name-pattern="^native caller v2 "
bench/fullstack-browser/runner.test.mjs`. It does not build, substitute or qualify a contender.

The implementation performs native work even when a capability is missing. A DOM success
message is never independent write evidence. An app with a real native alert store may
configure `"readback": { "path": "/its-independent-store-read" }`; this must be a read-only,
uncached native store endpoint returning `[{"item_id":"item_2","email":"...","target_minor":125}]`
(an `{"alerts":[...]}` envelope is also accepted).
The path is not invented by the runner, may not be the form response, and is read separately
before the journey and after every accepted/rejected write through the browser context's
`context.request`, sharing its cookie jar but not its DOM/POST response. Fresh case stores must start
empty, contain exactly one accepted alert afterwards and remain unchanged by rejections.
Every target defaults to `/api/alerts`; a manifest can select a different independent native
path. A missing port is a captured HTTP readback failure, never an empty store. No handler is
modified here. The separate native dependency commits now supply session stores for Corten,
Next Pages, Nuxt, React Router, SvelteKit, Astro, TanStack Start, Rails and Laravel. Leptos still
needs that port. Native dependencies are retained as separate commits, not copied into this
directory or included in its owned patches.

Loading Livewire in a Laravel layout does not qualify it. Qualification needs actual `wire:id`/`wire:submit` bindings and
observed component update POSTs. Rails needs real Turbo presence and Turbo navigation/form
requests; a plain controller document is not substituted for Hotwire. Architecture disclosure
uses observed page/runtime markers and requests, not the inventory's historical labels.
Hotwire binds the Home parser read to the same document and the one completed, non-prefetch
GET that started after the cleanup click call began and completed before the matching browser
history event. The native journal permits at most one additional request: a completed same-loader
Home GET with the exact Turbo prefetch header and its own cleanup ledger row. Replay refuses any
other request or ambiguous assignment, even for a request started earlier but still in flight
at cleanup. The prefetch stays in the request ledger; the navigation
proof alone does not attribute a resource or qualify cleanup.
The Hotwire resource diagnostic also records the exact module startup stack for its three
private prefetch listeners and module-level form listener when observed. A later Turbo
restart uses the same prefetch callback code but lacks the original startup stack. These
diagnostic receipts do not establish cleanup ownership on their own.
For the other registrations, the Rails-only observer compares the installed callbacks
with fields of the live Turbo session, Stimulus application, or connected alert frame.
An identical callback created by a different instance remains unclassified. These
claims are saved beside the native registrations and do not remove resources from the ledger.
Saved replay requires every registration to match one of those owners or an exact module
startup stack. It matches the scripts to the bodies Chromium received in the same loader and
binds the final clean Home scope to the browser's terminal inventory. The request, retired-DOM,
and worker checks still run independently.
The runner keeps the first snapshot if it sees Turbo's one-shot render frame or progress
bar timers, then checks for their release before reading DOM, outside the saved timing.
Unknown timers do not qualify. On same-document Home it retains
the first detached snapshot and waits for the observed requests within the existing cleanup
deadline. If that snapshot shows the pinned Turbo prefetch timer, the runner first lets its
100 ms scheduling window elapse. The hidden-document render timer must bind to the
native registration at the delivered Turbo module's literal zero-delay call site.
That timer and any Turbo progress refresh must be gone in the single settled check.
Both observations must retain the same scope inventory and account for each transient
detail. The original network and retired-DOM checks still apply.
The independent SSR parse also retains native markers, including bootstrap scripts that
hydration may remove; Astro's emitted ClientRouter module is an observed native marker.
Unrecognized markers stay explicitly unverified.

On Astro's JavaScript-enabled same-document actions, the settled sample waits for the
new route announcer to contain text and the native view transition to end, within the
existing action deadline. The visible-change timestamp is taken before this wait.
The prior announcement and action dispatch share that deadline. Each poll reads
the realm and announcement together without retaining the old node or taking a
resource-ownership sample. ClientRouter's seven persistent registrations must
match the exact served module and live document at both action checkpoints.
An enhanced action cannot replace the document. For item-route reads, the
first native fetch caller after the harness wrapper must have the same parsed
script ID and live context as the ClientRouter at both checkpoints, with a
digest matching its served response in that loader. A bounded prefix of
history updates at the old address may precede the one exact destination
before the DOM checkpoint; no further history events are admitted through
the settled identity read. The first Home sample must be clear
of unassigned work, and no ClientRouter script may load on Home.
The final action's live and retired scope inventory must still match at the
pre-Home sample. Retired roots must be empty, and Home uses an ordinary document
navigation to a layout without ClientRouter. No-JavaScript keeps its existing checks.

`mutationProbes` captures separate real HTTP POSTs through the same cookie jar after the
journey: a foreign Origin, cross-site Fetch Metadata, and a missing record. It discovers the
ordinary native form action and preserves its native hidden fields/CSRF in memory. Every
attempt is followed by independent store readback, even when the rejection status is wrong.
For Rails' action-bound CSRF forms, the native layout's generic CSRF token is sent as its
native header so the missing-record request reaches the handler rather than failing the
wrong action's token check. Tokens are never saved. Rails' native Origin rejection may be 422;
the missing-record check still requires 404 and every rejection must leave the store unchanged.
A separate browser context must still read an empty store. These protocol probes do not
claim to test browser SameSite-cookie enforcement or substitute for enhanced native forms.
For JavaScript-enabled Leptos, both native server-action refusals must leave the accepted
alert intact. Strict capture and saved replay check the same baseline and refusal readbacks.
Each server-action response must finish before its independent store read starts.
The submit observer removes its listeners before the action's DOM
resource checkpoint, including before any fallback DOM read on a failed action.
If removal cannot be confirmed, the interrupted write retains a refusal and
the harness closes its context without a follow-up DOM or store read. If
context closure is unconfirmed, no further case starts.

`functionalChecksPassed` separates actual DOM/navigation/form/input/readback/rejection/isolation
checks from lifecycle observations. Nonzero retired resources still fail the cell and are
retained in `lifecycleFailures`; a functional pass is never a cleanup or measurement pass.

`navigation.mjs` recognizes SvelteKit's physical `.../item_N/__data.json` only for a successful
JS-enabled native router fetch with an observed JSON `type:data`/data-node envelope and the
matching architecture. Wrong locale/item/transport/content/status/payload remains wrong.
The physical path and body hash remain in the raw ledger. Its exported
`normalizeSvelteKitCase` is the shared oracle's clone-only normalization hook, not a changed
gate or document fallback.

For these SvelteKit cases, a changed URL in the same document requires both the matching
data response and a Chromium history event in the original loader. Both native request
clocks must place the request after its action. Home also binds to the native header click
and retiring scope. The cleanup check recognizes the pinned router
and form modules' document registrations only when their call sites and delivered response
bodies match. If that exact one-shot timer is still present at both action samples, the
runner allows one more resource read after the normal observation interval, outside the
recorded action timing and within its original deadline. The first settled checkpoint
and its receipt stay in the action record; omitting the extra checkpoint leaves the timer
active and replay refuses. Replay uses the extra checkpoint only after it proves the full
observation interval and that only the timer disappeared. The document, scope, and other
registrations must stay the same.
Short navigation timers must be gone at the settled observation; a retained
page callback, request, or unknown resource still refuses the case, even when a one-shot
retired listener unregisters itself during the cleanup probe.

React Router Single Fetch is recognized from the mounted native `Form`, its owning React
fiber, the native route manifest and the observed `text/x-script` pooled envelope. Action
`data` and loader route envelopes are checked separately; physical `.data` URLs remain in
the ledger. `normalizeReactRouterCase` provides a clone-only oracle hook and refuses failed
or unfinished requests. A 404 status is captured independently from the visible error page;
an empty native 404 body still fails the visible-error check.

Next's mounted React handler is read independently before submission. For Nuxt, Chromium
must report exactly one native submit listener on the mounted alert form. The reader
recognizes the resource observer's exact wrapper, then follows the application's callback
only if its captured form is that same element. It checks that the form and registration
are still current before accepting the endpoint. Nuxt checks the locked production
build's callback, submit helper and request chain before resolving its item URL. Both
capture and replay require the bounded hash trace and a completed POST fetch with the same URL digest;
a document POST or an endpoint claim alone does not pass a JavaScript write. TanStack's
mounted React handler still uses its public native server-function URL. Discovery follows
bounded CDP lexical-scope reads without calling either handler. Receipts retain hashes
and the supported endpoint, not raw scopes, handler source or tokens. The HTML action
still applies with JavaScript disabled. Older source-bound group evidence uses its
measured checkout's validator.

To recheck the compiled Nuxt listener locally, use the locked dependencies and the
standard local Playwright Chromium install. The control starts only a loopback server:

```sh
npm --prefix bench/fullstack/apps/nuxt ci
npm --prefix bench/fullstack/apps/nuxt run build
BROWSER_NUXT_PRODUCTION=1 node --test --test-name-pattern="pinned Nuxt" bench/fullstack-browser/browser.test.mjs
```

Actions wait for actual observed request completion and, with JS enabled, a real animation
frame within the original action deadline. An interim cleared status message is not a settled
render. Late requests are checked again before each step's snapshot. Body-capture failures
retain their request-local error, and the final request ledger retains late completion or
failure evidence. CDP frame/loader facts distinguish observed document-replacement
cancellations from other native failures where identity is unambiguous; these annotations
do not waive failed requests, supply missing bytes, retry an action or increase its timeout.

The final pre-harness `requestLedger` is reconciled by ID and complete raw outcome with
exactly one action, cleanup-navigation receipt or retired-event probe. Cleanup navigation
requests are retained separately from the probe's quiescence check. Missing/duplicate IDs,
stale outcomes, body-capture errors, unexplained failures and late requests block strict
export, including when an earlier functional flag was positive. Network-observer and browser
errors are retained through that final boundary. `harnessClosedRequestLedger` is separate;
closing the context cannot supply native completion evidence.

An exactly observed Corten Home cancellation remains a failed request, even when the
replacement document loaded normally. The cell can report a complete failure only when its
current native capture also shows unchanged request ledgers, no new browser or network errors
through context close, and destruction of that exact browser target. Older captures without
the close observation remain incomplete. This does not prove why the canceled body was abandoned.

`upstreamLedger` retains actual numeric-source snapshots before/after the initial store read,
every action, mutation probes and cleanup, plus a final snapshot after the terminal observation
interval and before harness closure. The source has stable ledger and request identities;
reconciliation checks append-only history, actual finish/close receipts, complete phase
coverage and pending or unassigned work between phases and at the end. Fixture profiles must
have no source work across the entire interval, not just during actions. The runner and strict
exporter recompute these checks from raw snapshots. These receipts prove only the independent
numeric source's request outcomes, not application-server peer closure or worker-network silence.

`resources.mjs` installs observers before native scripts and records native add/remove/once/
abort listener lifetimes, timeouts/intervals/animation/idle callbacks, native DOM observers,
fetch/XHR/microtask work and EventSource/WebSocket/worker connections. DOM roots receive
observer-owned identities; callback-created work inherits the observed target's scope.
Global resources without provable ownership remain explicitly unattributed and prevent
qualification. Unattributed details list the entries counted in that same checkpoint,
not listeners whose weak targets have already been collected. Native framework
subscription internals and arbitrary Promise continuations
are not claimed to be enumerated. Known Playwright hit-target/removal-detection registrations
are retained separately with their observed `InjectedScript` call stacks, not charged to apps.
DOM-observer subscriptions are counted per observed target, including multiple marketplace
roots, repeat observation, native `unobserve` and `disconnect`. Callback-created work inherits
ownership only when the delivered targets identify one scope; mixed-scope work stays unattributed.

In newly captured JS evidence, the initial document's listeners on its own Window, Document,
Navigation or connected document-tree elements outside the Marketplace root, and observers on
its exact document element, can follow that document's native destruction proof. Replay requires
matching target and registration identities from the initial observations, an unchanged Marketplace
scope in the observations before a later journey action replaces the document, and the usual
native context, loader, network and terminal proof. Counts
stay recorded. Missing identities, later documents, same-document retirement and all other unknown
work still block qualification. Older evidence does not gain this proof.

The JS-enabled Leptos adapter can separately account for its two Window registrations
from hydration, one `click` and one `popstate`. The resource ledger and Chromium's native
registration stacks must identify the same registrations and Window in each observed
document, including both action checkpoints and the same-document Home cleanup through
the terminal sample, taken before the lifecycle journal seals. Replay binds the observer
to the document-start source, and checks the exact glue and Wasm body digests, call sites,
native script languages and contexts. Successful body receipts must follow a native
dispatch after the observing action on that document's loader. A new document must
supply its own proof.
Missing witnesses in historical evidence do not gain credit. A changed build needs its own
review and pin; a matching path or a Wasm-looking stack alone proves nothing.
Before a full run on updated Leptos build inputs, run the native Leptos check below
on the candidate source. Check both hydrated profiles; a successful image build
alone does not test the emitted assets or their listener call sites.

Cleanup clicks the app's real header link away, without forcing unmount, deleting native DOM,
clearing timers/listeners, or closing connections. For a same-realm retired root it dispatches
the actual registered event types (default action prevented) plus a retired-page event, then
observes resource counts, real DOM hashes, requests and errors for the bounded interval.
Leptos cleanup also dispatches a prevented click and a popstate on Window and checks the
same detached root. Extra registrations, retained work, requests or errors from the probe,
and unknown resources (including pending tasks) still refuse. This does not settle parser
URL identity or change the full-document replacement checks.
For Livewire, the retired alert form may still declare `wire:submit="save"`. The native runner
and both readers require the original form in the original scope: its connected component must
be registered before Home and absent both before and after the retired-page probe. For
hydrated writes, an isolated observer must see exactly one trusted submit on the mounted
form that declares `wire:submit="save"`. The same-document POST must start after the
submit in that action, match the observed same-origin update URL digest, and call `save`
on the bound component. A separate fetch with no trusted submit is not enough. No full
URL, POST body or call arguments are retained by this check. The detached method, action
and fields must still match the connected form.
If the submit observer's removal cannot be confirmed, the failed action is retained and the
application context closes before terminal observation.
Chromium observes entry to any submit callback during the retired-page probes, including
the prevented submit on the exact detached form via the document-start native dispatcher.
The probe stops before invoking a callback, even through a closed shadow slot and when
the listener ledger is empty. Unrelated debugger pauses refuse without claiming a callback.
Saved evidence must record no submit callback, an unchanged detached root, and no resources,
requests, or errors.
The declaration does not account for document-wide listeners, subscriptions or timers.
Both strict export and saved replay require the same proof tying those registrations to the live
document through the script and call sites.
Known one-shot progress timers may be present only during Home cleanup, and none may
remain when the final sample is sealed.
For an ordinary no-JS full-document journey, native CDP destruction and the replacement
binding can prove retirement instead. The dead realm's DOM, counts and event probe stay null.
The bounded window requires proved empty long-lived peer and worker populations, reconciled
request and upstream ledgers, and clean live landing observations. Landing parser requests
must complete within the cleanup deadline and before terminal observation starts. Work that
fails or arrives after that boundary remains in the ledger and cannot qualify. A browser
context closing is not that proof.

JS-enabled journeys can also prove specific full-document replacements, including the
required reset, missing-item and return navigations, without weakening same-document
resource or framework transport checks. An eligible full-document cleanup still requires a
settled, clean live landing through the terminal window; the dead DOM and counts are not
invented. See [the JS replacement proof and its limits](LIFECYCLE.md#js-enabled-document-replacement).

TanStack Start and React Router link to `/?marketplace-cleanup=1` from Marketplace as a fresh document without scripts.
Chromium must observe that exact Home request; ordinary `/` still hydrates for the separate Fullstack timing runner. In their JS cases,
the exact global listener registrations on Window and Document must stay stable at both
checkpoints of each action within one proved document, and again just before Home. The
Marketplace scope must stay live and unchanged within that document. React Router has the
same requirement for listeners on connected elements outside that scope. The separate native
proof must confirm the old document was destroyed and Home is clean. This does not excuse
new registrations, timers, subscriptions, or retained resources on a replaced Marketplace scope.

Next Pages uses the same proof for Window, Document and connected elements outside
the Marketplace root. Enhanced writes still use the original document. The known
Pages bootstrap timeout gets at most one bounded resource-only wait per action, within
the existing deadline; an active timer still blocks proof. The marked Home must have
no Script requests and remain the same clean native document through the seal. Run
`CORTEN_NATIVE_NEXT=1 node --test bench/fullstack-browser/next-native.test.mjs`
with the pinned tools and Docker to check both script modes on the production image.

`lifecycle.mjs` correlates observed instrumentation realms with native default execution
contexts, frame/loader commits, target discovery and page WebSocket/EventSource receipts.
The native journal is frozen before harness context closure; the post-harness journal is
separate. Worker network coverage, shared-worker ownership and server peer socket cleanup
remain explicitly unproved. The v2 journal captures initial/terminal target inventories,
continuous runtime-context lifetimes, bounded terminal probes and actual no-JS parser/CSP
provenance. The separate pure `validatePlatformRetirement` and `classifyNoJSRequests` exports
produce raw diagnostic proofs only, never a local qualification waiver. Workers, unknown
ownership/coverage or missing terminal receipts block the platform predicate. See
[the exact interfaces and proof boundary](LIFECYCLE.md).
Committed HTTP frame/loaders also require matched native document dispatch, response and
terminal receipts. Both pure validators require successful assets' own response receipts;
removing network coverage cannot become a positive empty-request proof.
Completed HTTP documents and observed parser inventories must also match native commits in
the reverse direction. Empty commit streams, orphan redirect continuations, missing mandatory
native fields and declared assets without matching dispatch coverage remain unknown. These
checks do not reconstruct deleted observations or change the 240 profiles.
Redirect links additionally retain the actual predecessor response's complete-URL hash, public
path/scheme/status and native header timing. Independent native network-stack request-time
receipts bind each dispatch in a reused-ID chain, including repeated identical URLs; missing
receipts cannot bridge a deleted middle hop. A bounded read-only parser observation retains
complete-URL hashes, not query strings, and binds declarations to their actual realm and scope.
Query-distinct assets require distinct matching URL identities; only exact-URL duplicates can
coalesce. Missing identities or changed observations remain unknown. Bounded native-clock
samples and response header/terminal timing reject reversed or future
native timestamps independently of host receipt order. Historical journals lacking these new
receipts remain unknown without rewriting their saved captures.

For Leptos with JavaScript enabled, the cleanup header link can render Home
in the same document without an HTTP navigation. The terminal parser read must
then match the browser's exact Home history event between the recorded click
and landing, on the original loader and context. The pre-click path must match
the original HTTP document's parser inventory. No other history event may
appear from that inventory through the native journal seal, even for a query-only
change or a detour that returns to Home. A missing or wrong frame cannot hide such an event.
This proves navigation only; the retired-root and pending-work checks still apply.

For a retained same-realm root, `retired.mjs` freshly extracts text, rows, forms and component
IDs from that actual detached node. It never reattaches the root or copies the previous page
model. Its route/locale metadata identifies the original observed document. Unavailable fresh
enhancement bindings are explicit and cannot become a passing strict capture.
On JavaScript Leptos same-document Home, the retained form must still declare the exact
server-function path and the same POST action observed on its connected root before the click.
The terminal item URL is bare, but its native form action includes `?seller=&sort=asc`.
Both full action digests must match that same-origin item action, bound to the last native
document receipt. The detached read does not establish a listener or a fetch; native writes
are proved separately.
Leptos enhanced writes also require the existing Chromium request journal to
show the loaded Leptos module and WebAssembly on the POST's initiating stack,
in the mounted document and action window. Replay matches both script IDs to
Chromium's independent language and main-world context observations, and each
parse to one unredirected asset request with headers observed before the parse
and a completed body before the action. Each asset and the POST need ordered
native dispatch, header and transfer-completion times as well as ordered
journal observations. A bounded Debugger read of the parsed
JavaScript source or Wasm bytecode must match the independently hashed Network
response bytes. The journal keeps hashes and lengths, not code or stack text.
The ordinary HTML fallback is unchanged.
With the pinned tools and Docker available, set `CORTEN_NATIVE_LEPTOS=1` and
run `node --test bench/fullstack-browser/leptos-native.test.mjs` to build the
production image and check the saved writes in a fixture and an API case.
This local check does not qualify the selected cases or the full group.

The fixed Nuxt benchmark app disables `experimental.appManifest`: it serves SSR
against a fixed deployment with no manifest-dependent redirects or prerendered
payload discovery. This turns off Nuxt's background manifest warmup and deployment
update detection for future builds, including Catalog. It is an app-input change,
not a timeout change or a recommendation for apps that use deployment updates.
Browser replay requires the exact compiled submit wrappers and five document-owned
listeners from the delivered runtime body and live default context. It requires the
same registrations until observed retirement. For marked Home, replay binds the
exact destination and live document through the terminal seal, rejects any
main-frame URL change after landing and any landing Script
requests, and checks that the resource checkpoints show no live registrations.
The separate [Nuxt HTTP test](../fullstack/apps/nuxt/marketplace-http.test.mjs)
checks for no script tags in the marked Home response, including inline scripts;
the Browser parser receipt does not enumerate inline scripts. Unknown listeners,
timers, and network traffic are not exempt.

Every invocation also writes `captures/<app>.json` (`browser-journey-capture/v1`) and
`captures/manifest.json` (`native-browser-strict-export/v1`). `capture.mjs` projects only
complete independently observed cases and calls `validateBrowserCapture`.
Every candidate/profile survives; partial failed/unsupported observations stay in the raw
summary, with null evidence in strict unavailable cells as that schema requires. The manifest
binds raw case and capture hashes and retains exact code/image/browser provenance. Failed,
unfinished, intentionally disabled preload and body-capture-error requests are never dropped
to make export pass. Native SvelteKit/RR paths map only through their recorded transport proof.
An oracle rejection is reported as a failed case, not normalized into success. Export does not
certify native qualification, comparative timing or load readiness.

Owned contexts are closed and closure is observed; owned Docker containers, anonymous volumes
and networks are removed with ownership checks in `finally`, including interruption/failure.
The raw schema preserves partial evidence. Full `browser-journey-capture/v1` qualification
still needs complete native dependencies, attributable retirement/probe evidence and the
complete matrix. `readyForLoad` remains false; this workstation run never certifies load.

Leptos retains the item form's ordinary HTML action for JavaScript-disabled writes.
For enhanced writes, the native form declares its typed server-function path. The observer
reads that declaration on the same mounted node it listens to and rechecks the method and
full action on the trusted submit. Capture and replay confirm the port against the initial
document request and bind the full action to the canonical item route with the default
seller and sort values. The observer reads the trusted event's native timestamp in a
Chromium isolated world during propagation and checks cancellation as the same event bubbles
to the window. The prevented submit must precede a same-document fetch to the exact,
query-free action URL from the matched code. Browser dispatch and terminal times cannot
fall after their corresponding journal receipts, apart from timestamp rounding. This establishes the observed order and code
provenance, not that the submit handler caused the fetch. The URL-encoded action must send the action's locale,
item, email and price exactly once each. Only a digest of those four fields is added to the
receipt, not the raw request body. The unredirected POST's own Chromium response body receipt
must match the SHA-256 and length of the decoded semantic response bytes, independently of that
request digest. Its body read must follow the transfer terminal and finish by action settlement,
before the DOM checkpoint. The dispatch wall time must agree with Chromium's independent
monotonic samples, and dispatch must follow the submit on Chromium's own clock. A bounded
pre-submit sample provides the active document's navigation origin; a submit after the
POST receipt refuses independently. The host's monotonic clock places the independent store read
after this action's DOM read and before its post-read resource checkpoint, even when the wall clock
records the same millisecond. DOM, store contents and cleanup checks still apply.
The HTML rejection probes are retained. Enhanced Leptos cases also require HTTP 403 and
unchanged independent store readback for both cross-site probes sent to the exact
server-function URL as URL-encoded requests accepting JSON. A parse error does not count
as refusal, and these requests do not test browser SameSite behavior.

Other limits: Chromium only; no repeated/rotated timing passes, changed-input output-cache
probes, load or production-HTTP qualification. React Router's intermittent historical native
form failure is unresolved; this driver adds no retry or timeout increase to hide it. Check
the per-case `formBefore`, DOM/error, request and failure observations to identify the exact
failing submission. All retained benchmark families are listed explicitly as not-run in this
new group, not removed or relabeled from their historical workloads. Unit-test stubs are
apparatus tests only, never native parity results. Repository-wide checks and independent
review remain the parent's responsibility because this lane owns only this directory and
does not spawn agents.
