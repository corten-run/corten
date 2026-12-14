# Localized Marketplace

The old nightly procedure is retired. Use the [group run](README.md#running):

```sh
node bench/remote.mjs --group localized-marketplace
```

## Framework groups

The [registry](../workloads/registry.mjs) selects Corten, Next.js, ASP.NET,
Django, Topcoat, Leptos, Gin and Drogon on one host. The
[bounded production checks](feature-contract.mjs) run before timing.
Missing required features exclude the candidate. Missing or contradictory
probe evidence fails the run. Feature admission is not a timing verdict.

## Outbound sockets for the HTTP source

HTTP-source apps use ports 1024 through 65535 and TCP TIME_WAIT reuse in
their private network namespaces. The memory-source apps do not need those
settings. A successful HTTP-source request must have an upstream read.

## Observed runtime versions

The group records image identities but does not start extra containers to
probe installed versions. An image label is not an observed runtime version.

## Finished results

Publish with `node bench/results/publish.mjs localized-marketplace <downloaded-run-directory>`
from a clean reporter checkout. See [publishing results](../results/README.md)
for provenance and publication limits. Check the failed-request percentages,
stops and exclusions before comparing the same profiles. Do not treat the
[historical baseline](README.md#results) as a run of the current matrix.
