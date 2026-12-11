- A failed [benchmark host lookup](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md) no longer leaves the collect lock behind when the request and worker are confirmed closed.
  ([#2947 Terminal benchmark collection keeps its lock after a read-only provider lookup fails](https://github.com/corten-run/corten/issues/2947))
