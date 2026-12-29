# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.7.2 (2026-12-29)

0.7.2 is a security release: 0.7.1 with the fix for
[GHSA-j36f-79qc-f93v A small nested request can overflow the stack and abort the server when a handler reads a type that holds itself](https://github.com/corten-run/corten/security/advisories/GHSA-j36f-79qc-f93v)
and no API change. Versions 0.2.0 to 0.7.1 are affected. On a release before 0.7.0, first set the
version of every Corten crate in `Cargo.toml` to `0.7.2` and read
[Upgrading from 0.6](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.7.0.md#upgrading-from-06):
`cargo update` alone does not leave your minor version. From 0.7.0 or older, also read
[0.7.1's notes](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.7.1.md). Then run
`cargo update -p corten-run`, naming every other Corten crate your app depends on in the same command
(`-p corten-ui`), and rebuild and redeploy every instance.

If your app reads a type that can hold itself, such as a tree of comments or a nested filter, read the
limits below: a value nested past them is now refused. They do not cover such a type where serde reads
it with `tag`, `untagged` or `flatten`: a request can still end the process there, so bound its depth in
the app. They count on threads with at least 2 MiB of stack, which Tokio's workers have by default. The
advisory lists the other cases left open and says how to find such types.

- Names in a form or query string nest at most 32 levels, and one value there or in a route's
  parameters at most 32 types. A JSON value nests at most 128 types. A read more than 8 levels deep is
  also refused once it has used 1 MiB of stack. A refusal is a 422 for a form body, a 400 for a query
  string, a path or a JSON body, and an error from `corten::json` or an agent tool. How deep a wide type
  reads depends on the build: a debug test may get a 400. Types with serde's `tag`, `untagged` or
  `flatten` are outside these bounds
  ([the bounds and their limits](https://github.com/corten-run/corten/blob/main/docs/design.md#limit-form-nesting)).

## Release archive

- [0.7.1](CHANGELOG.0.7.1.md)
- [0.7.0](CHANGELOG.0.7.0.md)
- [0.6.1](CHANGELOG.0.6.1.md)
- [0.6.0](CHANGELOG.0.6.0.md)
- [0.5.0](CHANGELOG.0.5.0.md)
- [0.4.0](CHANGELOG.0.4.0.md)
- [0.3.2](CHANGELOG.0.3.2.md)
- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
