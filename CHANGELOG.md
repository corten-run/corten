# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.6.1 (2026-12-23)

0.6.1 is 0.6.0 with one fix and no API change. To take it, run `cargo update -p corten-run`, naming
every other Corten crate your app depends on in the same command (`-p corten-ui`), then rebuild and
redeploy.

- The error page for a failure that is one visitor's stays private: when the failure's
  `Cache-Control` or CDN caching header names `private` or `no-store`, or it was one visitor's in
  another Corten app relayed inline, the page is sent `private` with no CDN caching header
  ([Error pages](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages)).

## Release archive

- [0.6.0](CHANGELOG.0.6.0.md)
- [0.5.0](CHANGELOG.0.5.0.md)
- [0.4.0](CHANGELOG.0.4.0.md)
- [0.3.2](CHANGELOG.0.3.2.md)
- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
