- The Native AOT benchmark image retries an Ubuntu package index size mismatch once before
  installing its compiler dependencies. Persistent mismatches, bad signatures and deadlines still
  stop the build. ([#2990 Recover CI image preflights from a transient Ubuntu package index mismatch without relaxing verification](https://github.com/corten-run/corten/issues/2990))
