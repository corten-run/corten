- An answer under 1,024 bytes, which is never compressed, no longer names `accept-encoding` in
  `Vary`, nor does its `304`; a short page sends `Vary: corten, accept`. An app layer or proxy that codes
  short answers names its coding itself: behind nginx's gzip, set `gzip_vary on`.
  [Response compression](https://github.com/corten-run/corten/blob/main/docs/guide/deploy.md#response-compression),
  [#3510 Name no coding in Vary on an answer too short to code](https://github.com/corten-run/corten/pull/3510)
