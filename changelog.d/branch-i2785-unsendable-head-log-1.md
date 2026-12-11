- Corten's HTTP/1.1 connection now warns when its encoder refuses a reply's head and closes without sending it. The warning gives the reason without exposing header values.
  [#2785 Log when the own HTTP/1.1 connection cannot send an answer's head](https://github.com/corten-run/corten/issues/2785)
