# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.3.2 (2026-12-09)

- Corten crates that use `serde_json` now require 1.0.157 or newer within 1.x. Rebuild and redeploy apps with the updated lockfile to pick up the fixes for [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) and [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html). See [#2898 serde_json 1.0.154 in every Cargo lock overflows the stack on a 127 KB RawValue-keyed body (RUSTSEC-2026-0650), which the agent feature's MCP endpoint parses before its token check](https://github.com/corten-run/corten/issues/2898).

- Corten crates now require exact matching versions of their Corten dependencies. If your app
  uses both Corten and the UI kit, upgrade them together.

## Release archive

- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
