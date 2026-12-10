# Native lifecycle evidence

Same-realm `browser-journey-capture/v1` gates still require a fresh retired-root probe.
An ordinary script-disabled full-document journey can instead prove replacement before
harness teardown. Its dead realm's retired DOM, counts and event probe remain unavailable.

## Receipts

The runner snapshots `native-browser-platform-lifetimes/v2` at the original cutoff, before the final resource read.
`harnessClosedLifecycle` is a separate journal after that closure and cannot certify native
navigation cleanup. CDP sessions are local to the runner's owned Chromium browser.

When the hosted startup-omnibox smoke cannot prove platform retirement, its failure
summary counts each affected request ID once and describes up to eight without printing
their IDs. It reports fixture/resource classes and receipt order relative to dispatch, the
replacement commit and the journal seal, not raw URLs or timestamps. Only on a request
refusal, the test looks for late responses and terminals for up to 200 ms after the proof
check, before closing the context. It distinguishes a late same-ID receipt for a single
dispatch, ambiguous reuse and no receipt seen in that window. It reports response timing
only for a matching frame, loader and resource type; a terminal is matched by request ID
alone. Multiple sealed responses or terminals are reported as ambiguous without timing.
A fixture label needs its exact URL digest; an ID already reused at the seal reports
no hop attribution. The sealed proof never uses these later receipts. This does not change
capture, replay or qualification.

For new runs the launcher explicitly passes `--enable-automation` and
`--disable-back-forward-cache`. Before enabling target discovery, the same
browser CDP session reads Chromium's command line under a
bounded deadline. The journal keeps only whether the required disable switch
was observed without a contradictory enable, the observation timestamps, and
the page target and context that replay matches to that inventory. It does not keep
arguments or command errors. Missing, false, unbound or out-of-window startup
evidence cannot prove document destruction: with the back-forward cache
enabled, a cached realm can disappear from CDP yet be restored on Back.
Same-document cleanup still needs its live retired-root observations. Replay
historical evidence with its exact measured source; do not infer a startup
observation for an older run.

For a JS-enabled replacement Home with same-origin GET fetches after landing settled,
the runner may retain a separate `lateHomeTail` receipt. It uses one native clock
sample and one target census after the final request ledger and upstream read, within
the remaining final network budget. The receipt names a prefix length in the
closure journal; it does not copy the journal, move the cleanup window or replace
the original resource checkpoint. A changed Home target, new network evidence
or an uncaught page error after the request ledger snapshot leaves the receipt
absent. Native v2 replay may use it to report an observed target failure, never
to qualify. Replay matches the original and extended network views against the
final ledger, checks the original resource and action boundaries, and checks the
native clocks. The initial, original terminal and tail samples must agree on a possible
clock offset, and each network timestamp must fit that bound at its host delivery time.
A late GET may start before the original journal closes and finish
in the tail. Only matching rows for those proved GETs are separated from the
original realm-retirement proof. The whole live execution-context census must match the original
terminal census with no intervening context events. A frame detach after the seal
must be removal in the existing teardown window, not a swap. Only the extra
same-origin GET fetches from that Home can explain
the failure. Their network terminals must precede the final upstream sample,
which must still account for all upstream work. Missing or ambiguous evidence,
including unrelated resources or late upstream work, still blocks the cell.

- `Runtime.executionContextCreated`: context ID, unique ID, default-world flag, frame ID.
- `Runtime.executionContextDestroyed`: context ID and unique ID when supplied.
- `Runtime.executionContextsCleared`: the exact previously observed live IDs at that event.
- `Page.frameNavigated`: frame/parent/loader IDs, URL scheme and public pathname.
- `Page.frameDetached`: frame ID and the native remove/swap reason.
- A fixed read in a specific live default context associates the instrumentation's actual
  random realm ID with that context and the observed frame/loader. Failed reads stay failures.
- A terminal `Runtime.evaluate` of the constant `1` addresses the observed **unique** context
  ID, never a possibly reused numeric ID. Only the specific context-not-found protocol result
  is recorded as such. A live result, missing association or any other error cannot prove
  destruction. This read is not an event probe and does not change oracle acceptance.
- `Network.webSocketCreated`, handshake response status and `webSocketClosed`, correlated by
  native request ID; no request/response headers, payloads or query tokens are saved.
- All page request/frame/loader IDs, resource type (including EventSource), method/public
  pathname, response status and native loading-finished/failed receipts. Worker networking
  is not included in that page session's coverage.
- Browser `Target.targetCreated`, `targetInfoChanged`, `targetDestroyed`: target ID, type,
  browser-context ID and opener ID when available. For Chromium's exact built-in omnibox
  popup, record a fixed marker, not the internal URL. No auto-attach pause or target termination.
- Successful `Target.setDiscoverTargets({discover:true})`: host command start/completion and
  actual empty native result recorded before the initial inventory. A target filter can hide
  workers from discovery and both inventories and cannot support the proof. A coverage flag
  or successful inventory cannot supply this receipt; a failed command records an observation failure.

## What this proves

Matched default-context destruction or a context-cleared receipt plus a committed replacement
loader can prove platform replacement of that observed realm. It cannot prove an event was
dispatched into the destroyed realm, read a fresh retired DOM or show its resource counts.
A WebSocket close receipt proves Chromium observed that socket close, not server peer cleanup.
A destroyed dedicated-worker target proves that target ended; absent receipts remain unknown.
Shared/service worker targets may outlive a document. Discovery is not proof of document
ownership, and page Network events do not enumerate worker-owned sockets. No browser global,
delegated framework listener or persistent worker is silently exempted from resource gates.

## Owned pure validators

`validatePlatformRetirement(journal, { realm, retiredAt, observationMs: 250, maxProbeMs: 1000 })`
returns `native-platform-retirement-proof/v1` with `outcome: proved|unknown|failed` and exact
binding/destruction/replacement/probe/request/socket receipts. `retiredAt` is an actual host
navigation-dispatch observation in the journal's `node.performance.now` clock. This is a
separate evidence predicate, not shared-oracle acceptance or native qualification.

The v2 journal includes successful Runtime/Page/Network enable receipts, browser target
discovery, initial and terminal `Target.getTargets` inventories and continuously observed
execution contexts. CDP has no separate query for all live page execution contexts: the
context inventory is explicitly derived from Runtime.enable enumeration and continuous
created/destroyed/cleared events. The validator reconciles both inventories against those
events. Coverage/session failures, missing unique identities, other same-context page/iframe
targets, child-frame contexts or any application-context dedicated/shared/service worker
target make proof unknown. Unknown browser-context ownership is not assumed unrelated.
Targets explicitly assigned to another browser context are not charged to this consumer.
Chromium's own headless startup omnibox is not an application target in either platform
retirement or worker-absence replay. It stays in the target ledger. The exception needs the
same marked, opener-free target in the app context at discovery and both inventories, with
creation recorded before the unfiltered discovery acknowledgement and no later change or
destruction. An unmarked, late or changed browser UI target proves nothing.
Both proofs reconcile discovery events with the initial and terminal inventories in journal order.
An unmatched target transition, changed target identity, destruction of the application page, or
uncovered child activity through the seal refuses. Later harness teardown is outside that proof.

If the hosted Home replacement smoke refuses with `uncovered-native-target-type`, its assertion
prints up to eight distinct observations through the seal: inventory or event, phase, coarse
target type and scheme, and the relationship that made it relevant. It prints no URLs, paths,
target or context IDs, or unrecognized strings. These are diagnostic hints, not an exception to the
proof or a copy of the journal.

The realm association itself reads the actual observer realm using `uniqueContextId`, not
a recyclable numeric context ID. A matched destruction/clear plus a different committed
loader and default context is required. BFCache/swap-only evidence cannot pass. The final
constant-read probe records both start and completion times; exact context-not-found must
complete within its declared bound in the terminal observation interval. Live execution
fails; timeout, generic protocol/session errors and absent evidence are unknown.

Every page-network dispatch retains native request/frame/loader IDs, parser initiator,
document path, redirect status and terminal success/failure receipt. Failed requests remain
in `nativeFailures`, never become successful work. The predicate requires terminal page
requests and socket close receipts; an open page socket has unknown initiator ownership,
not an infrastructure exemption. Old-loader dispatch after destruction fails. This proves
neither native functional parity nor server peer closure, upstream cancellation, fresh
retired DOM, zero resources or a retired event probe.

`classifyNoJSRequests(journal)` returns `native-no-js-request-proof/v1`, retaining every
request and native failure. It binds actual script-disabled context configuration, native
document/frame/loader, CDP parser initiator, DOM stylesheet/image/preload declarations and
observed header/meta CSP facts. The preload inventory records only links declaring preload,
modulepreload or prefetch. An inline icon is not a preload; this does not omit any HTTP
requests or alter their provenance requirements. Parser assets require direct parser provenance, a known
stylesheet initiator, or a stylesheet declared in the same Document's response Link header
and live DOM. The header proof requires a successful CSS response, matching document dispatch
and response URL digests, the same frame and loader, and response order. It retains no Link
text and does not change the initiator.
Playwright omits favicon URLs from its request ledger. The native journal still retains them.
An icon attempt at the default same-origin URL, bound to the current top-level document and
canceled before any HTTP-stack receipt, is reconciled separately. Replay derives the query-free
`/favicon.ico` URL from the loopback port in the independent document identity read and compares
its digest to the dispatch and commit. No raw URL is retained. The native dispatch must follow
the start of exactly one original action or cleanup window and the matching document response;
the cancellation must be received within that window. The attempt must match that phase's
observed document and loader. An outgoing item cannot supply Home's icon even after the click.
For a same-document item route, the existing HTML Fetch and parser proof can bind the
changed URL to the original commit and live context. The native icon dispatch must be
after that Fetch finishes, and its cancellation must be received by the route's parser
read. The original action window and all HTTP-stack contradiction checks still apply.
For SvelteKit data routes and Hotwire Home, the pre-wire icon must additionally
follow the route's proved history event. The Home attempt must match that
framework's existing cleanup observer and its resource checkpoint; neither
the action window nor the ordinary landing window moves.
For Leptos same-document Home, the existing parser and history proof can bind the live Home
URL to the original HTTP commit. The icon's document digest, frame and loader must match that
transition on the continuously live default context. Its earliest possible native dispatch
must be after the history event was received, and its cancellation must be received by the
existing after-cleanup checkpoint within the cleanup deadline. A matching URL or an earlier
history event alone is not enough. This accounts for a browser-only attempt, not what scheduled
it or an HTTP request.
For a replacement Home, new captures can bind one exact late icon cancellation received during
the existing native landing observation, after Playwright settlement but before terminal observation
and the original cleanup deadline. This adds no wait, changes no action or ordinary network cutoff,
and does not admit a late icon on replay without the matching capture record.
The evidence does not distinguish a declared icon from an implicit one. An `Other` dispatch
to the icon pathname with a prefetch purpose or Chromium's Link-preload flag is not an icon
candidate in either JS mode. Only true markers are saved, not header values or Link text.
A response-side extra-info receipt rules out a pre-wire cancellation even if Chromium reports
no normal response event. Only its request ID and observation time are recorded, not headers or
cookies. A second dispatch or any contradictory HTTP-stack or terminal receipt in the sealed
journal rules out the attempt. Any later native network receipt with the same request ID also
rules it out. The observer must cover the context until harness teardown starts; a premature
detach is not a close receipt. The closed journal cannot supply observations to the proof. An unrelated receipt
has no effect. An explicit fetch, image, prefetch, on-wire response, or unfinished attempt still
refuses if coverage is missing.
The app cleanup cutoff and journal seal do not move.
Chromium can load WebAssembly from a document's `rel=preload as=fetch` declaration with
JavaScript disabled. An `Other` request is a parser asset only when the known document
parser initiated a same-origin, non-redirected GET, one unconditional live preload has
the exact `.wasm` URL digest with no competing preload or prefetch, and the bound request
completed with HTTP 200 and `application/wasm`. The network-stack receipt must match
the response's request clock and show no speculative request-purpose header. Each
unconditional Wasm declaration must have a matched request, even if the saved ledger
contains none. Media-dependent preloads, application fetches, and missing or ambiguous
declarations still refuse.
The existing strict intentional-disabled-preload predicate remains
unchanged; Chromium can report its initiator as script/about:blank, which is retained, not
relabeled parser. A real CSP, unbound request, unrelated abort or application transport is
not classified away. Neither validator filters the strict export or qualifies a cell by
itself. All other qualification checks still apply.
Document classification also requires its own matched frame/loader/status response receipt
(or native redirect receipt); absent responses remain unknown even in a document-only ledger.
Asset classification cannot borrow an unverified document's CSP/ownership facts.
Both validators reconcile every observed HTTP commit's frame/loader/path with its final
native document request, response and loading-finished receipt, preserving redirect hops.
Every successful asset needs its own ordered, identity-matched response and terminal receipt.
If the real Chromium no-JavaScript loopback test cannot classify, it reports fixed boolean
and count fields for the two Wasm fixtures: document binding, declaration, response and
terminal, and the native ExtraInfo receipt, including its clock and arrival checks. This is
diagnostic output only; no journal rows, IDs, URLs, or header values go in that message.
For the positive loopback fixtures only, the server waits to finish each Wasm body until the
observer receives its matching native request ExtraInfo. This controls browser event order in
the test; a late, duplicate or missing receipt in a saved journal still refuses.
Missing whole network streams, missing committed loaders and deleted asset responses are
unknown coverage, not proof of no work. Page/Network enable receipts are required as well as
the declared coverage flags. The Chromium apparatus tests exercise these deletions against
actual journals and keep intact native redirect/parser/preload cases positive.
Reconciliation is bidirectional: every completed HTTP document needs its unique native commit
and its own parser URL inventory. A parser read at a changed address within the same Document
must instead meet the JS route check below. Empty commit streams cannot classify no-JS work.
A redirect continuation requires its preceding dispatch under the same request/frame/loader/
resource identity and the actual CDP `redirectResponse` URL hash, public path/scheme and status.
The hash binds the complete URL without retaining its query or headers. URL equality alone
does not identify a dispatch when a chain revisits the exact same URL. The journal separately
retains each native `Network.requestWillBeSentExtraInfo.connectTiming.requestTime`, but no
cookies or headers from that event. Ordered, unique network-stack receipts must account for
every dispatch in the request-ID chain; each redirect response's native `requestTime` must
match its preceding dispatch's independent receipt, with native `redirectHasExtraInfo` true.
It is not assumed equal to `requestWillBeSent.timestamp`. Missing, extra or ambiguous receipts
make the link unknown and cannot assign a later hop's response to an earlier dispatch.
Reused IDs and a continuation's status alone cannot identify an immediate predecessor. Missing
new identity/timing receipts in historical journals stay unknown; no saved journal is upgraded.
Mandatory dispatch, response, terminal and parser fields and their observation ordering are checked.
Observed stylesheet/image/script-preload declarations require matching native dispatches;
Only identical complete-URL hashes may share a coalesced request; path equality cannot merge
query-distinct resources. `recordDocument` starts a bounded read-only parser URL observation
using the actual realm's unique native context ID. It verifies the observer realm, scope,
document path and full declaration lists against the captured DOM before retaining URL hashes
and start/finish times. Complete URLs exist transiently in observer memory, not the journal.
Terminal observation drains these pending reads. A replacement realm, changed declarations,
failed read or missing identity remains unknown rather than borrowing another document's data.
Parser ownership, preload matching and stylesheet initiators use query-sensitive hashes too.
Deleted asset streams remain unknown.
Unobserved or cross-origin asset coverage is not invented from a DOM declaration.

Initial and terminal CDP `Performance.getMetrics` Timestamp samples retain their host round-trip
bounds. Native request/response/terminal timestamps must lie inside that monotonic interval and
the initial host/native clock-offset envelope. Each continuation must not precede its predecessor
dispatch. Native response timing retains `requestTime` and `receiveHeadersEnd`; the observed
header completion must follow dispatch and precede transfer finish or redirect continuation.
`responseReceived.timestamp` is notification time, which Chromium can report after native
`loadingFinished.timestamp`; it is not substituted for the actual header-completion timestamp.
Its own native time still must follow dispatch and header completion and precede its bounded
host delivery. No arbitrary clock epsilon or missing-timing fallback supplies proof.

Socket creation identities must be unique, and handshake/close receipts must conserve that
identity exactly once in observation order. A handshake after close, duplicate receipt,
missing native timestamp, backwards handshake/close time or time outside the same bounded
native-clock envelope leaves proof unknown. Creation has no native CDP timestamp, so its host
receipt is checked against the observation bounds and the subsequent handshake/close receipts;
no creation timestamp is invented. Handshake status must be a native HTTP status, not an
assumed successful upgrade. Socket receipts outside the observation interval cannot be dropped
to manufacture a positive proof. `row7.test.mjs` applies these mutations to an actual closed
Chromium socket and keeps the intact journal positive and unchanged. This is still not server
peer-closure evidence or a shared-oracle waiver.

Raw journey sidecars include `platformRetirementProofs`, `platformCleanupProof` when relevant,
and `noJSRequestProof` for no-JS profiles. These individual diagnostics cannot qualify a case.

## Script-disabled full-document journeys

The runner, exporter and verifier derive `documentNavigationProof` from the pre-teardown raw
receipts. Every action after arrival must replace its previously bound default realm. The new
loader, active scope and parser observation must identify the same document within the action
window. The real header link must lead to one successful landing document, with a clean live
resource checkpoint both before and after bounded terminal observation. Each old context
must be destroyed and fail its unique-context read. Reused realms, BFCache, scope swaps and
extra navigation do not qualify.

The capture marks retired scopes with `basis: "platform-destruction"` and `owned: null`. Final
cleanup has null dead-realm counts, DOM and event probe, and retains all cleanup requests.
The original same-realm rules for live callbacks, DOM mutations, resources and event probes
still apply. Native image, DOM, functional, process and apparatus proof still apply.

Continuous discovery and terminal inventory must prove that there were no relevant workers and
no long-lived application peers. Ordinary completed HTTP keepalive is not a long-lived peer.
A present worker, stream or socket remains unproved even after CDP close; the runner has no
server-side peer receipt collector. The independent numeric source and browser request ledgers
must reconcile through the terminal observation window, with no pending or unassigned work.

## JS-enabled document replacement

The JS producer, exporter and verifier independently derive `jsDocumentNavigationProof` for
the actions whose default realm really changes. A same-document action still needs its
ordinary resource observations and its framework's native request transport. The proof
binds each replacement to its native document request, matched context destruction,
replacement loader, and terminal unique-context probe. It uses strict JS request
reconciliation, not the no-JS parser or disabled-preload exceptions.

An initial document listener can use the existing connected-element identity when its
target is a direct child of one native ShadowRoot and its connected host is a direct
child of the light document's standard `<html>` element. The observer checks the exact original
target, root and host at each checkpoint. A nested root, a missing or disconnected target
or host, or movement to a different root or between light and shadow trees does not carry
that identity. It is not a live landing exemption or a change to the DOM proof.

<a id="corten-same-document-routes"></a>

### Same-document routes

Corten and Rails with enabled Hotwire can use an HTML GET for the contents link, filter, sort
and show-all actions and update the live address without a Chromium Document navigation. The
parser inventory keeps the original Document's dispatch, commit and inventory. A changed live address needs one
completed same-origin native HTML GET from the previous observed address in the same frame,
loader and continuously live default context. The complete URL digests include the query.
The Fetch keeps its own type and bounded body receipt; it never replaces the DOM's original
Document response reference. Native retirement uses this check only for parser coverage.
The Browser ledger independently binds that Fetch to the named action, expected public query,
DOM checkpoint and matching final browser response. The semantic transport must be `fetch`
for Corten or `turbo` for Hotwire, with Turbo observed and enabled on the initial page.
The latter remains a Chromium `Fetch`, not a semantic `fetch` or a `Document`. Missing,
duplicate, late or unrelated route evidence refuses. Script-disabled actions and actual
replacements still need native Documents.
The JS peer check reuses those action-bound matches only for that exact journal, including
its original completed Documents. It still checks workers, sockets, streams and unfinished
requests independently. A saved match or a match from another journal is not proof.

Read-only r163 evidence at measured source `6bb99172405e13fead92709ad4ceb729dd4babe3`
showed these four reads in each of 12 Corten JS cells. This is evidence for the route check,
not a new measurement or qualification of r163. Resource ownership, live landing, peer,
upstream and cleanup requirements are unchanged.

In r175 at measured source `c610af4f6090bad7ba3b38aa206f15ff0ef9bd57`, four Rails JS cells
retained complete network evidence for all four reads. The other eight JS cells lacked a
landing Fetch body; the no-JS stylesheet attribution failures are also separate. This route
check does not waive those failures or qualify r175.

### Livewire Home network evidence

The Livewire JS cleanup link can fetch Home HTML without replacing the document. Only a
marked Livewire context can bind that one native Fetch and its matching browser response
to the header click, the original item document and the distinct Home scope. The exact
loopback Home address and its existing post-cleanup resource checkpoint must agree with
the native parser read. The Fetch must finish by the first cleanup checkpoint; the bounded
read of its body may arrive later, by the parser observation. The default Home icon can be
attributed only if Chromium canceled it before reaching the HTTP stack, after the Fetch
completed and before the checkpoint.
The terminal inventory must bind the same default context and the exact Home URL hash from
the owned browser target, not just its pathname or the earlier parser read. A contradictory
address or default-context change after the first Home checkpoint also refuses. No native
network receipt, including a fresh Fetch or socket, or change in the browser request ledger
is allowed between seal and context close. The closure journal can contradict, but cannot
supply, the sealed icon cancellation.
This proves network ownership only; it does not clear a retained listener, DOM change or
resource gap.

### Corten landing and cleanup

When the actual cleanup link replaces the document, landing work must settle within the
cleanup deadline and before terminal observation. This variant supports the landing document
and its successful ordinary same-origin parser scripts, stylesheets and images only. The
settled and terminal landing checkpoints must both be free of retained Marketplace work.
Worker and long-lived peer absence and the final upstream ledger must be proved. A native request dispatched after
landing settlement blocks cleanup even if the summary assigns it to an earlier action.
An aborted Fetch in the old loader is not a parser asset and still refuses
qualification. For sealed native failure evidence, the reader can record one
Corten same-origin GET to the exact Home landing URL dispatched after the
cleanup click on both clocks, which received HTTP 200 headers and was canceled
before the observed destruction of that old realm. The request remains in the
native and semantic ledgers; other missing request or resource evidence still
refuses a complete failure result.

For the measured Corten runtime only, the live landing can retain its document-global
registrations. A fresh receipt binds the native registration stacks to the exact init
script and the executed module, whose digest must match the landing loader's measured
parser Script body and the reviewed runtime. Replay checks the exact call sites and native
target identities against both checkpoints in that live frame, loader, default context
and scope. Counts and script names do not establish ownership. A different runtime body,
changed or unknown target or registration, pending or Marketplace-owned work, or missing
proof leaves a nonempty landing unsupported. Old nonempty records do not gain this proof.
Dead-realm counts, DOM and the event probe remain null. Same-document cleanup still runs
the original event probe.

The Corten observer also retains these native registration receipts at the action's DOM
and settled checkpoints when it can bind every unowned entry to the executing module. A history
listener's target must be the exact entry still in the browser's navigation entry list,
not an object with the same key. The observer records the identity of an active 65 ms
one-shot clock, not intervals or other timers. If this exact clock is still active at
the DOM read, capture allows its dwell before the resource checkpoint, once and only
within the existing action deadline. The recorded action timing is unchanged. Both
resources remain counted. Replay accounts for them only when both checkpoints bind
the same HTTP 200 Script body to the same native document, and the settled checkpoint
finds the timer gone within the action deadline. Every
previously observed Marketplace scope must remain in that realm's census, and replaced
roots must own nothing. It also checks the last checkpoint against pre-cleanup
before requiring the normal native document retirement proof. Only this exact Corten
proof can account for earlier unowned resources in a failed Home replay. A proved
aborted Home request is reported as a diagnostic, but does not establish a complete
attempt through context close. A fully proved late Home dispatch remains a target
failure, not a passing comparison.

## No-JS request boundary

The alternative keeps `document` transport for no-JS workload actions, including form POSTs.
Successfully observed parser assets and intentionally disabled preloads are classified separately,
not dropped. Each action request must match its native method, URL, frame/loader, outcome and
phase. Only a classified same-origin script preload that Chromium blocked before the HTTP
stack, with the native `csp` terminal and independent failed browser receipt, lacks the usual
stack dispatch receipt. A real CSP, an abort, an extra application fetch, a body-capture failure
or unmatched/pending work still blocks the proof.

## Bounded native observations

`work/lifecycle/w25/summary.json` records four fixture profiles and 44 actual actions against
clean Nuxt/React Router images built at `f1974c056`. Both React Router profiles and Nuxt mobile
no-JS passed functional checks, not qualification. Nuxt JS retained a build-manifest request
that did not complete within the action deadline. Its retired native form also issued an
actual POST `/api/marketplace/item_1` during the detached event probe (status 200); the ledger
retained one listener and one pending task. This is post-retirement application work to review
at `bench/fullstack/apps/nuxt/app/pages/marketplace/[locale]/[id].vue` (`submitAlert`), separate
from document-level framework infrastructure and the full-navigation contract boundary.

The journal's old-unique-context probes observed context-not-found while DOM/resource/event
probe fields for destroyed realms remained unavailable. `captures/manifest.json` validates all
ten strict files with all 24 profiles retained; none is a fully captured passing group. No
full matrix, comparative timing, readiness waiver or shared-oracle edit was performed.

`work/lifecycle/w27/summary.json` additionally records the v2 journal against a clean native
React Router image at `7bc125b86`: one `fixture-en-US-mobile-no-js` profile, 11 real actions,
passing functional/DOM checks, ten journey retirement predicates plus final platform cleanup
proved. The parser classifier retained all 94 page requests: 12 documents, 34 parser assets
and 48 intentionally disabled preloads with their actual native failed receipts intact.
The previous w26 journal retains six unknown final-landing-page requests; w27 adds an actual
observation of that destination's asset declarations rather than rewriting the older evidence.
Both strict qualification and readiness remain false under the unchanged shared oracle.

An actual w27 final-retirement binding is realm 141126c267d610f425689bf03b2f4178, numeric
context 25, unique context `2126592634671779275.-3616000808792517322`, frame
`0AF45C70B00A677D06713438510E6BD2`, loader `E1CCAD96F844BB05EF0BEA3956006FFE`.
`Runtime.executionContextsCleared` contains that exact numeric/unique pair. The same frame
commits loader `4211239077BBF319B2F22F188D3F39DD` at `/`, with default context 27 and unique
context `4200417748653844733.-802785212106649483`. The terminal old-unique-context read records
the exact native context-not-found error between host times 32532.7889 and 32535.1054 ms,
inside its 1000 ms deadline and before harness closure. These identities are observed native
receipts, not synthetic resource counts or a successful event probe in a dead realm.
