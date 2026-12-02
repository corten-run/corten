- When the HTTP/1.1 differential test compares a 400 with a 431, it checks the head limit
  when the 431 begins. App behavior is unchanged. [#2446 The differential gate's head-limit class lists a 431 sent before the limit was reached, and a refusal that does not close](https://github.com/corten-run/corten/issues/2446).
