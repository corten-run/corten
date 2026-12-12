# Native measurement admission

This supplements the runner README without changing the shared mixed workload or
marketplace checker. Existing captures are not retroactively qualified.

## Immutable upstream identity

The measured load injector returns `{ "traceparent": "00-<trace-id>-<span-id>-00" }`
from each authenticated operation arm. The driver sends this standard W3C Trace
Context header on native discovery, primary and readback HTTP requests. Each phase
has a different trace ID. A POST and its native redirects retain the primary trace.

Each native API client must propagate the incoming trace ID to its upstream record
fetch, including work delayed beyond the native response. Forwarding `traceparent`
unchanged or creating a valid child span with the same trace ID is supported. Capture
the context per native request; a process-global "current operation" is incorrect.
No trace exporter, cloud telemetry or application storage change is required.

`load-upstream.mjs` routes observations by immutable trace ID and validates the record
path against that operation. It never falls back to a currently armed path. Missing,
invalid, unknown and wrong-path identities are retained as failed orphan evidence.
An old delayed second fetch remains charged to the old operation after another arm.
Native clients without propagation are unsupported for measured API windows, not
silently timed. This is an implementation dependency for every selected candidate,
not an image-qualification option. Native ports are outside this runner's ownership.

The final ledger retains all operations, events, pending work and after-seal requests.
Non-write primary API reads require exactly one fetch. Native writes retain their
actual saved fetch count (at least one), including POST/303/GET revalidation permitted
by the shared oracle. Final drift, extra work after the saved observation and leaks
still reject admission. Preparation/readback operations remain separate.

## Committed build inputs

Use `--build --measure` from a clean checkout. No external attestation is needed.
The observed JSON responses establish what the application returned, not how it
parsed or serialized the record.

Every automatic build uses a retained Git archive of its resolved commit, not the
working directory. Docker receives that exact archive buffer on stdin with its native
Dockerfile. Ignored or untracked files cannot enter `COPY . .`. Each context archive is
hashed, compared with the tracked input snapshot and bound in image labels.
Corten's Dockerfile copies the root context, so its build inputs cover the entire
tracked checkout. Inputs are compared before and after the build and again at
measurement admission; the immutable image must have matching clean build labels
for the selected commit, context and profile. `--build` resolves HEAD unless an
explicit `--build-ref` is given. Dirty harness diagnostics cannot qualify measurements.

## Native DOM and resource evidence

`snapshot.mjs` extracts the existing mixed page schema from actual native HTML. It
retains marketplace visibility, control, table and text checks, but validates local
POST actions according to mixed's discovered-action contract. The GET filter must
retain the planned localized record path, even when an inline POST result has another
URL. No DOM action is rewritten and no expected markup enters this extractor.

Resource merging validates each original Docker stream's receipt order before merging
boundary samples. Backwards clocks are rejected rather than repaired by sorting. The
original stats log and JSON remain evidence; duplicate receipt timestamps remain real
duplicates and cannot fill sampling gaps. Whole-window boundary/gap checks still apply.
