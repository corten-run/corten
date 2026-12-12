# mixed-production

Measured commit: `ac299f4fc886d8e12647da8fa54fef367fa46f9d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T13:28:18Z

Runner exit: 0

The run did not pass the functional gate. 9/9 adapters recorded every steady window for both sources. The run was not eligible for a throughput comparison.

Rates are attempted primary operations per second over elapsed time including drain, shown as median [min–max] across all recorded steady windows, including rejected windows. Only windows marked measured by the runner count as accepted. Rates are diagnostic, not successful throughput or capacity. A dash means no rate was recorded.

| Adapter | Functional checks | Functional findings | Fixture ops/s | HTTP-upstream ops/s |
|---|---|---|---|---|
| corten | Fail/incomplete: 50/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40) | 8.071 [8.021–8.099] (3/3 recorded; 3 accepted) | 1.334 [1.330–1.335] (3/3 recorded; 0 accepted); calibration rejected |
| aspnet | Pass: 53/53 | — | 8.062 [8.048–8.082] (3/3 recorded; 3 accepted) | 1.360 [1.355–1.361] (3/3 recorded; 3 accepted) |
| spring | Fail/incomplete: 47/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40); Expected a deadline response, got completion (cells 10, 15, 35) | 7.632 [7.570–7.736] (3/3 recorded; 3 accepted) | 0.369 [0.368–0.369] (3/3 recorded; 0 accepted); calibration rejected |
| django | Fail/incomplete: 50/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40) | 7.442 [7.438–7.470] (3/3 recorded; 3 accepted) | 0.963 [0.963–0.964] (3/3 recorded; 0 accepted); calibration rejected |
| express | Pass: 53/53 | — | 8.121 [8.086–8.174] (3/3 recorded; 3 accepted) | 1.358 [1.358–1.361] (3/3 recorded; 3 accepted) |
| fastapi | Pass: 53/53 | — | 7.690 [7.687–7.763] (3/3 recorded; 3 accepted) | 1.354 [1.353–1.354] (3/3 recorded; 3 accepted) |
| topcoat | Fail/incomplete: 50/53 | Expected a deadline response, got completion (cells 10, 15, 35) | 8.107 [8.082–8.214] (3/3 recorded; 3 accepted) | 0.373 [0.373–0.373] (3/3 recorded; 0 accepted); calibration rejected |
| gin | Pass: 53/53 | — | 8.187 [8.161–8.207] (3/3 recorded; 3 accepted) | 1.360 [1.356–1.360] (3/3 recorded; 3 accepted) |
| drogon | Pass: 53/53 | — | 8.228 [8.183–8.275] (3/3 recorded; 3 accepted) | 1.357 [1.357–1.357] (3/3 recorded; 3 accepted) |
