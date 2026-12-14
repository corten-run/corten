# mixed-production

Measured commit: `12de6b2574ff49873b0ce25ebfdee0931e84972d`

Host: `c-8` (sfo2), CPU: `unknown`, architecture: `unknown`

Started (UTC): 2026-12-13T05:04:19Z

Runner exit: 0

The run passed the functional gate. 9/9 adapters recorded every steady window for both sources. The run was not eligible for a throughput comparison.

Rates are attempted primary operations per second over elapsed time including drain, shown as median [min–max] across all recorded steady windows, including rejected windows. Only windows marked measured by the runner count as accepted. Rates are diagnostic, not successful throughput or capacity. A dash means no rate was recorded.

| Adapter | Functional checks | Functional findings | Fixture ops/s | HTTP-upstream ops/s |
|---|---|---|---|---|
| corten | Pass: 53/53 | — | 7.969 [7.933–7.986] (3/3 recorded; 3 accepted) | 1.361 [1.360–1.362] (3/3 recorded; 3 accepted) |
| aspnet | Pass: 53/53 | — | 8.086 [8.034–8.103] (3/3 recorded; 3 accepted) | 1.365 [1.363–1.366] (3/3 recorded; 3 accepted) |
| spring | Pass: 53/53 | — | 7.640 [7.637–7.662] (3/3 recorded; 3 accepted) | 1.339 [1.338–1.344] (3/3 recorded; 3 accepted) |
| django | Pass: 53/53 | — | 7.242 [7.196–7.251] (3/3 recorded; 3 accepted) | 1.344 [1.343–1.345] (3/3 recorded; 3 accepted) |
| express | Pass: 53/53 | — | 8.062 [8.041–8.094] (3/3 recorded; 3 accepted) | 1.359 [1.357–1.360] (3/3 recorded; 3 accepted) |
| fastapi | Pass: 53/53 | — | 7.767 [7.748–7.861] (3/3 recorded; 3 accepted) | 1.355 [1.338–1.355] (3/3 recorded; 3 accepted) |
| topcoat | Pass: 53/53 | — | 8.057 [8.027–8.103] (3/3 recorded; 3 accepted) | 1.362 [1.361–1.365] (3/3 recorded; 3 accepted) |
| gin | Pass: 53/53 | — | 8.113 [8.100–8.140] (3/3 recorded; 3 accepted) | 1.363 [1.363–1.364] (3/3 recorded; 3 accepted) |
| drogon | Pass: 53/53 | — | 8.129 [8.115–8.156] (3/3 recorded; 3 accepted) | 1.361 [1.359–1.361] (3/3 recorded; 3 accepted) |
