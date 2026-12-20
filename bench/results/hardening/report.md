# hardening

Measured commit: `2c95a9b3685aabba3949a72c9735b6ed451403a6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-20T04:58:27Z

Runner exit: 0

108/108 cells observed. The recorded matrix passed its observation gates. These are bounded functional observations, not throughput or a stress ranking.

| Adapter | Observed cells | Production result | Missing production features |
|---|---|---|---|
| corten | 12/12 | qualified | — |
| aspnet | 12/12 | qualified | — |
| spring | 12/12 | gaps-observed | host, jsonCache, jsonCompression, jsonHeaders, live, page500, pageCache, pageCompression, pageHeaders, pageScripts, permissions |
| nextjs | 12/12 | qualified | — |
| django | 12/12 | qualified | — |
| express | 12/12 | qualified | — |
| gin | 12/12 | qualified | — |
| drogon | 12/12 | qualified | — |
| topcoat | 12/12 | qualified | — |
