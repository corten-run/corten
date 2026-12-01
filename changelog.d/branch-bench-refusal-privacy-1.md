- Benchmark diagnostics no longer expose saved command text or failed Docker output in alert-probe cleanup.
  See [#2077 Bench evidence checks still print a saved container entrypoint or command through assert's diff](https://github.com/corten-run/corten/issues/2077)
  and [#2121 The alert probe's published cleanup record keeps the Docker client's message for a failed create or removal](https://github.com/corten-run/corten/issues/2121).
