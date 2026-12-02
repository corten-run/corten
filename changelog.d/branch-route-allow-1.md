- Host refusals and middleware responses no longer inherit a matched route's `Allow` header.
  The router's own 405 still lists the supported methods. See [#2638 Keep a route's Allow header off the host check's refusals](https://github.com/corten-run/corten/issues/2638).
