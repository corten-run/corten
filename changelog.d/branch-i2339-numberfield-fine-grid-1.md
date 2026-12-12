- On fine decimal grids that use its fallback, NumberField preserves stored prefills without JavaScript. Its keys skip steps that read as the same number and stop at the exact-arithmetic limit. The handler still rejects off-grid values.
  [#2339 NumberField End and PageUp can miss the last submittable step below an unaligned maximum](https://github.com/corten-run/corten/issues/2339)
