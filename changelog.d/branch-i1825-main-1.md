- Corten skips a cache-header shape check when it cannot affect a staged response's cache policy.
  Hand-written `Cache-Control` and typed `NoStore` keep their existing behavior
  ([#1825 A Public page costs 3,300 instructions more than the same page for one visitor, before anything is kept](https://github.com/corten-run/corten/issues/1825)).
