- An answer under 1,024 bytes, which is never compressed, no longer names `accept-encoding` in
  `Vary`, nor does its `304`; a short page sends `Vary: corten, accept`. An app layer that codes
  short answers names its coding itself.
  [Your own middleware](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#your-own-middleware),
  [#3510 Name no coding in Vary on an answer too short to code](https://github.com/corten-run/corten/pull/3510)
