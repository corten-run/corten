- Staged routes reuse precomputed scope defaults to skip redundant compression checks on simple buffered answers, without changing their bytes or `Vary` headers.
  [#3037 Reuse scope defaults in buffered compression](https://github.com/corten-run/corten/pull/3037)
