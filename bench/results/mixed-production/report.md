# mixed-production

Measured commit: `bff389aac85b7802a32d9fd033828418a448715d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T05:36:09Z

Reported runner exit: 0

Host, start time and exit come from the manually reconstructed `remote.json`, not a launcher receipt.

The run did not pass the functional gate. 9/9 adapters recorded every steady window for both sources. The run was not eligible for a throughput comparison. Not all CPU roles were explicitly pinned.

Rates are attempted primary operations per second over elapsed time including drain, shown as median [min–max] across all recorded steady windows, including rejected windows. Only windows marked measured by the runner count as accepted. Rates are diagnostic, not successful throughput or capacity. A dash means no rate was recorded.

| Adapter | Functional checks | Functional findings | Fixture ops/s | HTTP-upstream ops/s |
|---|---|---|---|---|
| corten | Fail/incomplete: 50/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40) | 7.865 [7.816–7.960] (3/3 recorded; 0 accepted); calibration rejected | 1.331 [1.330–1.332] (3/3 recorded; 0 accepted); calibration rejected |
| aspnet | Pass: 53/53 | — | 7.847 [7.847–7.978] (3/3 recorded; 0 accepted); calibration rejected | 1.358 [1.356–1.358] (3/3 recorded; 3 accepted) |
| spring | Fail/incomplete: 47/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40); Expected a deadline response, got completion (cells 10, 15, 35) | 7.487 [7.479–7.756] (3/3 recorded; 3 accepted) | 0.369 [0.369–0.369] (3/3 recorded; 0 accepted); calibration rejected |
| django | Fail/incomplete: 50/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40) | 7.311 [7.207–7.472] (3/3 recorded; 3 accepted) | 0.958 [0.958–0.959] (3/3 recorded; 0 accepted); calibration rejected |
| express | Pass: 53/53 | — | 7.975 [7.950–7.978] (3/3 recorded; 0 accepted); calibration rejected | 1.356 [1.356–1.357] (3/3 recorded; 3 accepted) |
| fastapi | Pass: 53/53 | — | 7.540 [7.538–7.659] (3/3 recorded; 3 accepted) | 1.346 [1.345–1.351] (3/3 recorded; 3 accepted) |
| topcoat | Fail/incomplete: 50/53 | Expected a deadline response, got completion (cells 10, 15, 35) | 7.908 [7.894–8.018] (3/3 recorded; 0 accepted) | 0.373 [0.373–0.373] (3/3 recorded; 0 accepted); calibration failed |
| gin | Pass: 53/53 | — | 7.973 [7.915–8.135] (3/3 recorded; 0 accepted) | 1.360 [1.359–1.361] (3/3 recorded; 3 accepted) |
| drogon | Pass: 53/53 | — | 7.937 [7.915–8.050] (3/3 recorded; 0 accepted); calibration rejected | 1.357 [1.356–1.359] (3/3 recorded; 3 accepted) |

Corten's cancellation finding: [#3085 Corten keeps a cancelled request's upstream call running after the client's FIN, where ASP.NET and Express cancel it](https://github.com/corten-run/corten/issues/3085).
