# Validating live results

Both [Live Delivery](README.md) and [Recoverable Live](../recoverable-live/README.md)
check browser observations as they are collected. The driver builds from the
recorded sources and checks the running image and container. It compares the
native requests and frames with the resulting DOM, visible effects, row work
and resource counts. A missing acknowledgement, timeout or failed cleanup
cannot count as an absent observation.

For each app, `<app>-<scenario>.json.gz` contains the journey. An app must pass
every journey before the driver starts fan-out on that same instance. Each
`<app>-fanout-<clients>.json.gz` binds the qualifying files to the readers,
publications, frame samples and kernel observations for that level. The
`<app>-measurements.json` manifest lists attempted levels and their digests.
A failed attempt retains its evidence without a successful summary. Before
writing coverage, the driver checks that each gzip and manifest still matches
the bytes it produced. Publish the original output directory without editing
or rearranging files. Publication does not repeat these integrity checks.

Each pass's `coverage.json` lists parity and measurement separately for every
selected app. The round's own `coverage.json` names the planned passes, and only
a round whose every pass is complete can set `readyForLoad`. This is not a
throughput ranking. [Publication](../results/publish.mjs) reads those files and
the completed fan-out measurements, and counts a pass that failed or never ran. Missing files named by the manifest are errors;
unattempted levels have no measurements.

The Live tests generate native traces and corrupt individual observations to
exercise the checks. The browser lifetime tests also exercise a real Chromium
disconnect, cancellation, refused teardown and publication of both groups.
