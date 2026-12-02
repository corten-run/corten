- Host refusals and fresh responses from middleware no longer inherit a matched route's `Allow`
  header. The router's own 405 still lists the supported methods; middleware that edits that
  response may keep, replace or remove the header. See [#2638 Keep a route's Allow header off the host check's refusals](https://github.com/corten-run/corten/issues/2638).
