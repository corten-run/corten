- Linux apps start faster when the executable carries a GNU build ID. Corten uses it
  for the retained layout key instead of reading the whole executable.
  [#3370 Hashing the executable for the retained-layout key adds 1.2 ms to every process start (+13.7% on Marketplace's cold start)](https://github.com/corten-run/corten/issues/3370)
