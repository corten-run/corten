- Corten's HTTP/1.1 connection now warns when it closes without sending a reply because its head cannot be written. The warning gives the reason without exposing header values.
  [#2785 Log when the own HTTP/1.1 connection cannot send an answer's head](https://github.com/corten-run/corten/issues/2785)
