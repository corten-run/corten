- Check whether a page can be gzipped without looking up each digest field on a kept hit.
  A digest in the final headers or named in `Trailer` still prevents recoding.
  [#3179 A kept gzip page hit costs 1.31% more instructions since failure media types and digest-preserving compression landed](https://github.com/corten-run/corten/issues/3179).
