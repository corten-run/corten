# mixed-production

Measured commit: `d3053ab76bf9c493b4275f8283052487fa230dbf`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-12T04:59:47Z

Runner exit: 0

The run did not pass the functional gate. 9/9 adapters recorded every steady window for both sources. The run was not eligible for a throughput comparison.

Rates are attempted primary operations per second over elapsed time including drain, shown as median [min–max] across all recorded steady windows, including rejected windows. Only windows marked measured by the runner count as accepted. Rates are diagnostic, not successful throughput or capacity. A dash means no rate was recorded.

| Adapter | Functional checks | Functional findings | Fixture ops/s | HTTP-upstream ops/s |
|---|---|---|---|---|
| corten | Pass: 53/53 | — | 8.237 [7.794–8.346] (3/3 recorded; 3 accepted) | 1.362 [1.359–1.362] (3/3 recorded; 3 accepted) |
| aspnet | Pass: 53/53 | — | 8.278 [8.024–8.324] (3/3 recorded; 3 accepted) | 1.362 [1.361–1.369] (3/3 recorded; 3 accepted) |
| spring | Fail/incomplete: 47/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40); Expected a deadline response, got completion (cells 10, 15, 35) | 7.719 [7.525–7.768] (3/3 recorded; 3 accepted) | 0.368 [0.368–0.369] (3/3 recorded; 0 accepted); calibration rejected |
| django | Fail/incomplete: 50/53 | Cancellation: upstream work leaked or was unaccounted for (cells 1, 4, 40) | 7.588 [7.465–7.654] (3/3 recorded; 3 accepted) | 0.965 [0.963–0.966] (3/3 recorded; 0 accepted); calibration rejected |
| express | Pass: 53/53 | — | 8.151 [7.821–8.364] (3/3 recorded; 3 accepted) | 1.358 [1.348–1.363] (3/3 recorded; 3 accepted) |
| fastapi | Pass: 53/53 | — | 7.902 [7.619–7.966] (3/3 recorded; 3 accepted) | 1.356 [1.339–1.360] (3/3 recorded; 3 accepted) |
| topcoat | Fail/incomplete: 50/53 | Expected a deadline response, got completion (cells 10, 15, 35) | 8.066 [7.821–8.157] (3/3 recorded; 3 accepted) | 0.373 [0.373–0.373] (3/3 recorded; 0 accepted); calibration rejected |
| gin | Pass: 53/53 | — | 8.321 [7.973–8.420] (3/3 recorded; 3 accepted) | 1.365 [1.365–1.366] (3/3 recorded; 3 accepted) |
| drogon | Pass: 53/53 | — | 8.325 [7.977–8.341] (3/3 recorded; 3 accepted) | 1.362 [1.360–1.364] (3/3 recorded; 3 accepted) |
