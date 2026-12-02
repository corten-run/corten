- Corten's server avoids restoring a submit-key response extension that nothing will read after
  cache settlement. Rebuilt answers stay private and outer layers still see the mark
  ([#2291 Rebuilding a request and response in middleware adds five allocations even for unkeyed JSON on the 0.3.1 candidate](https://github.com/corten-run/corten/issues/2291)).
