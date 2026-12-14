# Reviewing a bench/fullstack app

The [app implementations](apps/) are shared by several groups. If an app is set up in
a way its framework's users would not deploy, tell us what to change and why. The
[original comparison and review record](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md) are historical.

## What to check

Check the affected group's workload, not the retired Fullstack round. For example,
[Catalog](../catalog/README.md) compares a locale-neutral item page,
[Marketplace](../marketplace/README.md) does request-time localization, and
[JSON API](../json-api/README.md) checks the record and how the app obtains it.

- Use the framework's ordinary production configuration and documented worker settings.
  Explain any departure from the defaults, including [upstream pooling](README.md#caveats).
- Keep the same work per request. Do not cache the rendered page or JSON, prerender
  the page at build time, bypass the upstream, or tune only to pass a check.
- Preserve the group's markup, interactions, response rules and resource limits.
  Keep [matched-profile](README.md#the-matched-tier) changes separate from defaults.

## How to propose a change

Open a pull request for the adapter. Include the app, commit, deployment rationale,
and results of the applicable native tests and group parity checks. Name a failing
stage without posting private logs or fixture text. The old standalone app checker
is retired. For a measured comparison use the [remote runner](../REMOTE.md);
a new result does not revise the [published results](../results/README.md) of earlier builds.

A review that finds nothing to change counts too: say so in an issue or a pull request.
