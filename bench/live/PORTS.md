# Recoverable Live application ports

What an app under `apps/` must provide for [Recoverable Live](../recoverable-live/README.md)'s
browser journeys. Each runs the native-feed profile: 1,044 events and queue/history limits of
1,024/1,025. The history budget includes Corten's transient insert-before-evict entry; its
steady replay retains 1,024. [Live Delivery](README.md)'s load test does not use this interface.

Each directory is independently owned and built. Do
not edit another app, the registry, or the shared oracle to make a port pass.

Read `native.mjs` (deployment registration), `parity.mjs` (browser driver and raw
evidence verification), and the independent
`apps/aspnet` implementation. The application trace
contract is documented in `../workloads/live.mjs`; that module is an OFFLINE oracle,
not application code. No app may import it to manufacture state or observations.

## HTTP control interface

- `GET /` serves the real framework browser application and its keyed renderer.
- `POST /parity/configure` receives `{initial,queueLimit,historyLimit}`. Reset only
  with no live readers. Answer `{configured:true,framework:REGISTRY_ID,version}`.
- `GET /parity/snapshot` is an authoritative read, not the oracle. The conventional
  response is `{through,rows,work:{reads:1,rows:N}}`. A framework-native snapshot
  envelope is allowed with an explicit lossless verifier binding.
- `GET /parity/resources` returns actual owned `subscriptions`, `connections`,
  `pendingTasks`, `queueLimit`, `queueEvents`, `queuePeak`, `historyLimit`,
  `historyEvents`, `historyPeak`. Peaks are cumulative mutation-time instruments,
  not maxima of periodic samples. Include process CPU/memory and buffer inventory.
- `POST /parity/publish` receives `{event}` and acknowledges `{seq,resources}`.
  Reject nonconsecutive writes with HTTP 400 before changing state. Events are
  `{seq,effectId,key,op,row?}`; `op` is upsert or remove. Preserve effect identities.
- In explicit native-feed fault setup ONLY, the same endpoint also accepts
  `{events:[...]}` (1 to 1,044) and returns `{acks:[{seq,resources},...]}`. Validate
  every event and consecutive sequence before any mutation; reject empty, mixed
  event/events, malformed or gapped batches with 400. Invoke the identical native
  write path per event and retain each mutation-time counter/peak. Expose
  `liveApp.publishBatch(events)` with one acknowledgement barrier, recording each
  actual write acknowledgement/resources before releasing queued native effects.
  This avoids 1,025-plus network round trips merely constructing a recovery fault;
  it does not reduce native writes or change the 10-second gates.
- `POST /parity/control` accepts `{action:"hold"}`, `{action:"drop",seq}`, and
  `{action:"duplicate"}`. Hold the actual native server consumer until overflow;
  drop one actual delivery to exercise a gap; repeat one actual wire delivery.
  Native reconnect implementations may additionally use `disconnect`/`reconnect`.

The existing SSE ports use `/parity/events?from=N`, `ready` with
`{from,status:"accepted"|"expired",resources}`, `update` with the event, and
`overflow` with `{outcome:"resnapshot",resources}`. This spelling is NOT a required
native transport: register a reviewed raw-wire binding rather than serving a
common EventSource client under a WebSocket/LiveView/Turbo framework name. Keep raw
CDP messages and HTTP bodies; normalization cannot invent missing observations.

An app-local `wire.mjs` must export synchronous `wireEvents(network)`,
`wireSnapshots(network)`, `wireResources(network)` and `wireResumes(network)`.
`wireResumes` returns all actual native ready/cursor acknowledgements, including
initial readiness, as `{from,status:"accepted"|"expired"}` in native frame order.
Do not infer cursor outcomes from application records or later snapshots.
`wireResources` returns every
actual resource payload recorded by the client from native ready/overflow or
other resource-bearing frames, in native frame order. Do not include HTTP resource
responses or publication acknowledgements: the shared verifier binds those
separately. The entire resource object, including peaks and buffer/process fields,
must match its recorded observation. No counter synthesis or omitted raw payloads.
The integration owner registers `wire` and `wireModule`
in `native.mjs`; the runner hashes the module as part of the app source. Native
WebSocket records have `kind: native-websocket-received` / `native-websocket-sent`
and CDP's `response.payloadData`, opcode and timestamp; creation records retain the
URL. SSE records have `kind: native-sse`, `eventName`, `data`, `eventId`, timestamp.
HTTP request records retain method/URL/body; JSON response records retain status,
headers and body. Native WebSocket snapshot envelopes are allowed instead of a
second HTTP read. Bindings must verify native envelope/key/sequence semantics, not
search arbitrary strings for something resembling an expected fixture event.
Declare a non-default `topology` for multiple application/broker processes. The
runner retains `docker top` PID/parent/name inventory, and applies a shared 1 CPU /
1 GiB budget to the container. Extra containers need an explicit integration,
attributed budgets and owned cleanup; never omit them from provenance.

## Browser interface

Expose `window.liveApp` with `records`, a `through` getter, and async methods
`setup(settings)`, `publish(event,probe=false)`, `disconnect()`, `reconnect()`,
`hold()`, `drop(seq)`, `duplicate()`, `settle()`, `detach()`, `released()`, and
`state()`. `state` may be synchronous. Trace actual DOM rows, cumulative applied
effect IDs and an independently incremented visible effect counter. Snapshots
replace rows without invoking per-event effects. Duplicate/gap deliveries must be
observable even when the native runtime correctly rejects their effects.

Use native lifecycle cancellation and prove server reader/task cleanup. Record
publication acknowledgements before application effects (the existing clients use
an acknowledgement barrier, retaining actual receive times separately). After
detach, the runner publishes a cleanup probe and observes unchanged DOM/effects
and zero owned resources for at least 150 ms after its acknowledgement, aligning
each reader's `performance.timeOrigin`. All of an app's journeys
must retain the same complete build/container/topology provenance.
Disconnect, missed-updates and expired-cursor journeys require exactly 1, 3 and
historyLimit+2 native writes while disconnected, respectively, and a native cursor
acknowledgement consistent with the observed resume. Negative controls retain the
exact distinct malformed requests, not merely repeated HTTP 400 responses.
A passing subset does not qualify the full registry.
Missing ports stay visible; no transport-only placeholders count as implemented.
