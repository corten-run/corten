- Corten now checks strings of 128 bytes or more for HTML and JSON escapes sixteen bytes at a time instead of eight. The output is unchanged.
  [#1809 Text is tested for a byte to escape eight bytes at a time: sixteen at a time, as two word tests joined, takes 5 to 20% fewer instructions a request for the catalog page and its JSON](https://github.com/corten-run/corten/issues/1809)
