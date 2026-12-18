- `corten::listeners`, and so `serve`, asks for a listening queue of 1,024 connections for each
  CPU below 32, where every `per_core` worker accepts from that one socket (4,096 on 4 CPUs), so a
  burst of connects no longer waits a second for a SYN retry; Linux caps it at
  `net.core.somaxconn`. [Your own listeners](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#your-own-listeners),
  [#3449](https://github.com/corten-run/corten/pull/3449)
