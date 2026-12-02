- Middleware that rebuilds a request without extensions no longer allocates replacement tracking
  when the selected handler takes no arguments and the app has no layout reads ([#2291 Rebuilding a request and response in middleware adds five allocations even for unkeyed JSON on the 0.3.1 candidate](https://github.com/corten-run/corten/issues/2291)).
