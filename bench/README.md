# Benchmarks

What Corten is measured with, one folder for each question. None of this is part of the workspace
or of what an app installs.

- To see the latest figures, read the [published results](results/README.md).
- To run a group, use the [remote runner](REMOTE.md): it makes a host, runs the group there, brings
  the results back and then deletes the host. If the results cannot be brought back, the host stays
  up, and costs money, until you delete it.
- To check whether a change to Corten made a request slower, start at
  [Pull requests, item 2](../CONTRIBUTING.md#pull-requests).

## Against other frameworks

The [workload guide](workloads/README.md) says how the apps of each group are chosen and what their
rows can be compared for.

| Folder | What it reads |
| --- | --- |
| [catalog](catalog/README.md) | One HTML product page whose fields are all strings |
| [json-api](json-api/README.md) | JSON endpoints, with and without an upstream |
| [marketplace](marketplace/README.md) | A localized marketplace page and its JSON |
| [mixed-production](mixed-production/README.md) | Reads, writes and slow requests together |
| [fullstack-browser](fullstack-browser/README.md) | The same journey in a real browser |
| [client-heavy](client-heavy/README.md) | Screens that do most of their work in the browser |
| [live](live/README.md) | Live updates to many clients, and all of them reconnecting |
| [recoverable-live](recoverable-live/README.md) | Whether a live screen is right after a failure; pass or fail, not a time |
| [hardening](hardening/README.md) | Ordinary reads before and after requests that hit a limit |

[fullstack](fullstack/README.md) holds the apps several groups share, and
[browser](browser/README.md) the build inputs of Client Heavy.

## Corten against itself

| Folder | What it reads |
| --- | --- |
| [request-cost](request-cost/README.md) | Instructions and allocations of a request, on every pull request that can change them |
| [placement](placement/README.md) | Cycles of a request across code placements, for one change and for the [trend](placement/trend/README.md) of each release |

## Finished experiments

[http2](http2/README.md) and [nodelay](nodelay/README.md) keep the figures two decisions rest on.
Their drivers are retired.

## Shared by the runners

- [workloads](workloads/README.md): the registry of groups and apps, evidence helpers, and the notes
  on each refresh of their versions.
- `remote.mjs`: the remote runner.
- `load-tool.mjs` and `load-lead.js`: the pinned load generator and how it opens connections.
