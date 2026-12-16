- An app starts about 0.8 ms sooner: Corten hashes its executable for the layout key with XXH64 instead of SipHash, in larger reads, about 2.4 times as fast on an 8 MB binary.
  [#3370 Hashing the executable for the retained-layout key adds 1.2 ms to every process start (+13.7% on Marketplace's cold start)](https://github.com/corten-run/corten/issues/3370).
