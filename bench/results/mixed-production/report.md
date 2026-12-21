# mixed-production

Measured commit: `2c95a9b3685aabba3949a72c9735b6ed451403a6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-20T04:58:49Z

Runner exit: 0

The run passed the functional gate. 9/9 adapters recorded every steady window for both sources. The run was not eligible for a throughput comparison.

Rates are attempted primary operations per second over elapsed time including drain, shown as median [min–max] across all recorded steady windows, including rejected windows. Only windows marked measured by the runner count as accepted. Rates are diagnostic, not successful throughput or capacity. A dash means no rate was recorded.

| Adapter | Functional checks | Functional findings | Fixture ops/s | HTTP-upstream ops/s |
|---|---|---|---|---|
| corten | Pass: 53/53 | — | 8.609 [8.533–8.621] (3/3 recorded; 3 accepted) | 1.371 [1.368–1.372] (3/3 recorded; 3 accepted) |
| aspnet | Pass: 53/53 | — | 8.660 [8.628–8.780] (3/3 recorded; 3 accepted) | 1.371 [1.369–1.373] (3/3 recorded; 3 accepted) |
| spring | Pass: 53/53 | — | 8.273 [8.187–8.322] (3/3 recorded; 3 accepted) | 1.348 [1.347–1.350] (3/3 recorded; 3 accepted) |
| django | Pass: 53/53 | — | 7.482 [7.458–7.667] (3/3 recorded; 3 accepted) | 1.348 [1.345–1.349] (3/3 recorded; 3 accepted) |
| express | Pass: 53/53 | — | 8.746 [8.637–8.864] (3/3 recorded; 3 accepted) | 1.370 [1.367–1.373] (3/3 recorded; 3 accepted) |
| fastapi | Pass: 53/53 | — | 8.299 [8.211–8.304] (3/3 recorded; 3 accepted) | 1.363 [1.361–1.363] (3/3 recorded; 3 accepted) |
| topcoat | Pass: 53/53 | — | 8.678 [8.666–8.706] (3/3 recorded; 3 accepted) | 1.372 [1.370–1.374] (3/3 recorded; 3 accepted) |
| gin | Pass: 53/53 | — | 8.698 [8.604–8.734] (3/3 recorded; 3 accepted) | 1.374 [1.370–1.374] (3/3 recorded; 3 accepted) |
| drogon | Pass: 53/53 | — | 8.656 [8.563–8.742] (3/3 recorded; 3 accepted) | 1.369 [1.369–1.372] (3/3 recorded; 3 accepted) |
