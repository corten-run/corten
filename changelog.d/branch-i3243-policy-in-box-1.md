- Eligible buffered API answers on the native HTTP/1 server keep their original body allocation when deferring security headers.
  [#3243 Carry a deferred API policy in the whole body's own box, without a second allocation or a shared reference count](https://github.com/corten-run/corten/issues/3243)
