- The guide says to turn off SQLx 0.8's idle and lifetime limits on a pool, also one given to
  `corten-cluster`: the pool's sweep for them can spin a server thread until a restart
  ([#1673 SQLx 0.8.6 can spin a listings-feed worker in pool maintenance](https://github.com/corten-run/corten/issues/1673)).
