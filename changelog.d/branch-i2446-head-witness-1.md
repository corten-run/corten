- The HTTP/1.1 differential test now checks the head limit when a 431 begins, not after later
  bytes have arrived. App behavior is unchanged. [#2446 The differential gate's head-limit class lists a 431 sent before the limit was reached, and a refusal that does not close](https://github.com/corten-run/corten/issues/2446).
