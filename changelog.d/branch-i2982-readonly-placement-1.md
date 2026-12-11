- An approved independent benchmark launch that fails its read-only placement check before writing intent no longer strands its two owned locks when transport close is uncertain.
  [#2982 A failed read-only placement check leaves both official benchmark launch locks held](https://github.com/corten-run/corten/issues/2982).
