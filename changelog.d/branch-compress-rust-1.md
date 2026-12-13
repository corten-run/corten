- Feature `compress-rust` builds Corten's compression without zstd, so with no C compiler; browsers that offer zstd get Brotli or gzip. `compress` is unchanged.
  [#3268 A Corten app needs a C compiler only for zstd: four ways to remove it, measured, and a pure-Rust compress-rust feature recommended](https://github.com/corten-run/corten/issues/3268)
