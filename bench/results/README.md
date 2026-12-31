# Benchmark results

These reports compare the measured adapters on the same workload within each run. They are
observations at the listed commits and host sizes, not a framework-wide ranking or a comparison
between runs. A failed, incomplete, or unsupported cell is not a zero. The reports retain the
native verdicts; publication does not requalify a run.

The remote droplets and the native Linux Evidence job use Ubuntu 26.04. Results before this
change used Ubuntu 24.04, so rows from the two guest generations are not host-identical. The
host line includes the guest CPU model and architecture. The same size and region can
land on different CPUs. The remote job records these fields when it logs the Node version
and returns them with its exit status. Marketplace and Client Heavy also record a CPU
model in their results. The publisher
uses those observations, never its own machine. Node's `x64` and `arm64` appear as `x86_64`
and `aarch64`. Missing, conflicting or unrecognized values appear as `unknown`, including
when regenerating older reports.

## Republish a group

From the repository root, with the downloaded output of the
[#3073 Run a benchmark group on a throwaway droplet with its own runner](https://github.com/corten-run/corten/pull/3073) already on disk:

    node bench/results/publish.mjs <group> <downloaded-run-directory> [reporter-checkout]

Pass the directory containing the completed run's `remote.json` and `results/`, even if the
runner exited nonzero. The command updates that group's report, measured commit, small
regeneration inputs, and this index. It never runs a benchmark or talks to the benchmark host.
Pass the path to a trusted local reporter checkout if the native tool here cannot read that
run's summary. For example, the published c-32 Catalog run needs the checkout that knows
its c-32 layout.

Catalog, Marketplace and JSON API use their native report tools on the downloaded inputs.
The publication keeps structured tables, not source traces or free-form error output.
The native tools calculate those table values at import; to apply a new calculation,
republish from the downloaded run. Other groups keep just the counts, status and measurements
used by the publication script.

[Mixed Production](mixed-production/report.md) reports functional findings alongside
load-paced operation rates, not successful throughput. A steady window can record a rate
without passing its timing checks, so the table shows recorded and accepted counts separately.
A successful launcher exit does not mean the functional gate passed.

Regenerate any checked-in report without the download:

    node bench/results/publish.mjs <group>

Review the result against the source summary before committing. Publish no logs, traces,
raw archives, credentials, host identifiers, or captured pages.

The site's certificate (`examples/corten-site`) shows each group's run and Corten's result, and
its tests hold them to this index and the reports. After a republish, run
`cargo test -p corten-site` and update what fails in
`examples/corten-site/src/cert.rs`: the group's run in `GROUPS` (its commit and date, in one place
for groups that share a run) or a number in its result. The tests also write two files from these,
the table in the repository's `README.md` and the list of cells where another app does better than
Corten (`examples/corten-site/src/trailing.tsv`). A run that rewrites one fails, so run it until it
passes, and commit both with the reports.

<!-- Group index -->

| Group | What it measures | Measured commit | Date (UTC) | Result |
|---|---|---|---|---|
| catalog-page | Lean HTML rendering from memory and an HTTP upstream | `cf73f7e97ea5` | 2026-12-24 | [Report](catalog-page/report.md) |
| localized-marketplace | Localized HTML and neutral JSON under production load | `60b9ea013ff8` | 2026-12-30 | [Report](localized-marketplace/report.md) |
| hardening | Bounded HTTP resilience, directly and through a deployed edge | `2c95a9b3685a` | 2026-12-20 | [Report](hardening/report.md) |
| json-api | JSON API throughput, request latency, and server cost | `60b9ea013ff8` | 2026-12-30 | [Report](json-api/report.md) |
| mixed-production | Mixed production journeys and steady operation rates | `2c95a9b3685a` | 2026-12-20 | [Report](mixed-production/report.md) |
| fullstack-browser | Native Marketplace journeys across browser profiles | `12de6b2574ff` | 2026-12-13 | [Report](fullstack-browser/report.md) |
| client-heavy | Mounting and updating interactive browser screens | `60b9ea013ff8` | 2026-12-30 | [Report](client-heavy/report.md) |
| live-delivery | Updates to 1,000 and 10,000 clients, and every client reconnecting at once | `60b9ea013ff8` | 2026-12-30 | [Report](live-delivery/report.md) |
| recoverable-live | Missed updates, expired history and slow readers in a browser, pass or fail | `ba28a7d6c1c4` | 2026-12-22 | [Report](recoverable-live/report.md) |

<!-- End group index -->
