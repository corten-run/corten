# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.7.2 (2026-12-29)

0.7.2 is 0.7.1 with one fix and no API change. To take it, run `cargo update -p corten-run`, naming
every other Corten crate your app depends on in the same command (`-p corten-ui`), then rebuild and
redeploy every instance. If a handler reads a type that can hold itself, such as a tree of comments
or a nested filter, read the limits below: a value nested past them is now refused.

- Form, query and route parameter names and values nest at most 32 levels, JSON values at most 128 types, and a read more than
  8 levels deep is refused once it has used 1 MiB of stack: as input that does not fit, or a 400 for JSON. How deep a wide type
  reads depends on the build: a debug test may get a 400. Types with serde's `tag`, `untagged` or `flatten` are outside it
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
