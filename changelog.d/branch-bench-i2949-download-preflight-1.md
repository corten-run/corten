- [Benchmark collection](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md) reserves the download file after checking the host. A failed lookup no longer leaves an empty file that blocks the next collect.
  ([#2949 Reserve the benchmark archive download only after the host lookup succeeds](https://github.com/corten-run/corten/issues/2949))
