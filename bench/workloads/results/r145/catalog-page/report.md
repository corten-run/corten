# Lean catalog page: r145 (native run c145)

All eight contenders completed the official attempt, including Proa. Six passed every timed phase. Express and FastAPI recorded request timeouts at 256 users; their measurements are retained, but neither is eligible for a performance comparison.

Measured commit: `04cfdc13cd1787eb9329651e4327233420f9a86f`.
Started: 2026-11-30T04:12:02.583Z; finished: 2026-11-30T07:23:55.346Z.
Fixture SHA-256: `f76eecaecb5af637b524d8f518e0341bde9bcbafd81e2ff14001972966fad8c5`. Group contract SHA-256: `fff1d9843a1f4934744a0022f36d042c20fb4d7d910e3dc7eb96fef7b4fbc779`.

Three passes per contender and data source: 30 s warmup, then 60 s each at 150 req/s, 64 users, and 256 users. Page timing only, with identity encoding. The correctness gate also checks JSON. The two upstream request workers and their coordinator share a two-CPU, 512 MiB budget.

| CPU role | Quota, cores | Logical CPUs |
|---|---:|---|
| App | 1 | 1 |
| HTTP upstream | 2 | 2-3 |
| Load generator | 12 | 4-15 |

## Throughput at 64 users

Medians and [minimum, maximum] are from three passes. Successful requests/s excludes failed requests. Figures describe this round, not a change from an earlier round.

| Framework | In-memory page, req/s | HTTP-backed page, req/s |
|---|---:|---:|
| corten | 26,962 [25,829, 29,264] | 8,920 [8,014, 9,266] |
| aspnet | 5,942 [5,712, 6,342] | 3,227 [3,146, 3,386] |
| express (ineligible) | 5,322 [5,061, 5,464] | 1,691 [1,621, 1,795] |
| fastapi (ineligible) | 2,245 [2,055, 2,354] | 254 [235, 283] |
| axum-maud | 24,136 [23,520, 25,446] | 8,192 [7,603, 8,954] |
| drogon | 17,599 [17,553, 18,447] | 5,280 [5,023, 5,368] |
| gin | 10,764 [9,796, 11,699] | 4,141 [3,726, 4,179] |
| proa | 18,652 [17,280, 21,438] | 7,219 [6,918, 7,563] |

## Timed outcomes

At 256 users, Express recorded 12 timeouts on HTTP pass 1. FastAPI recorded 46, 40, and 36 on fixture passes and 6, 7, and 3 on HTTP passes. Those phases recorded no HTTP errors or dropped iterations. This does not establish the cause.

| Framework | Profile | Phase | Passed / failed | Successful req/s | Attempted req/s | Failed requests | Dropped |
|---|---|---|---:|---:|---:|---:|---:|
| corten | fixture-page | fixed | 3 / 0 | 150.01 [150.00, 150.01] | 150.01 [150.00, 150.01] | 0 [0, 0] | 0 [0, 0] |
| corten | fixture-page | sat64 | 3 / 0 | 26,962.13 [25,828.86, 29,264.18] | 26,962.13 [25,828.86, 29,264.18] | 0 [0, 0] | 0 [0, 0] |
| corten | fixture-page | sat256 | 3 / 0 | 23,273.95 [22,854.27, 26,181.53] | 23,273.95 [22,854.27, 26,181.53] | 0 [0, 0] | 0 [0, 0] |
| corten | api-page | fixed | 3 / 0 | 150.00 [150.00, 150.01] | 150.00 [150.00, 150.01] | 0 [0, 0] | 0 [0, 0] |
| corten | api-page | sat64 | 3 / 0 | 8,920.06 [8,013.91, 9,266.05] | 8,920.06 [8,013.91, 9,266.05] | 0 [0, 0] | 0 [0, 0] |
| corten | api-page | sat256 | 3 / 0 | 7,801.84 [7,221.88, 8,443.15] | 7,801.84 [7,221.88, 8,443.15] | 0 [0, 0] | 0 [0, 0] |
| aspnet | fixture-page | fixed | 3 / 0 | 150.00 [150.00, 150.00] | 150.00 [150.00, 150.00] | 0 [0, 0] | 0 [0, 0] |
| aspnet | fixture-page | sat64 | 3 / 0 | 5,941.71 [5,712.39, 6,341.79] | 5,941.71 [5,712.39, 6,341.79] | 0 [0, 0] | 0 [0, 0] |
| aspnet | fixture-page | sat256 | 3 / 0 | 5,274.63 [5,139.34, 5,772.29] | 5,274.63 [5,139.34, 5,772.29] | 0 [0, 0] | 0 [0, 0] |
| aspnet | api-page | fixed | 3 / 0 | 150.01 [150.00, 150.01] | 150.01 [150.00, 150.01] | 0 [0, 0] | 0 [0, 0] |
| aspnet | api-page | sat64 | 3 / 0 | 3,226.67 [3,146.31, 3,385.68] | 3,226.67 [3,146.31, 3,385.68] | 0 [0, 0] | 0 [0, 0] |
| aspnet | api-page | sat256 | 3 / 0 | 2,937.88 [2,755.71, 3,111.08] | 2,937.88 [2,755.71, 3,111.08] | 0 [0, 0] | 0 [0, 0] |
| express | fixture-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| express | fixture-page | sat64 | 3 / 0 | 5,322.25 [5,061.03, 5,464.39] | 5,322.25 [5,061.03, 5,464.39] | 0 [0, 0] | 0 [0, 0] |
| express | fixture-page | sat256 | 3 / 0 | 5,251.34 [5,102.83, 5,343.03] | 5,251.34 [5,102.83, 5,343.03] | 0 [0, 0] | 0 [0, 0] |
| express | api-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| express | api-page | sat64 | 3 / 0 | 1,691.47 [1,620.95, 1,794.54] | 1,691.47 [1,620.95, 1,794.54] | 0 [0, 0] | 0 [0, 0] |
| express | api-page | sat256 | 2 / 1 | 1,508.02 [1,411.33, 1,549.30] | 1,508.02 [1,411.53, 1,549.30] | 0 [0, 12] | 0 [0, 0] |
| fastapi | fixture-page | fixed | 3 / 0 | 150.01 [150.00, 150.01] | 150.01 [150.00, 150.01] | 0 [0, 0] | 0 [0, 0] |
| fastapi | fixture-page | sat64 | 3 / 0 | 2,244.93 [2,054.88, 2,353.62] | 2,244.93 [2,054.88, 2,353.62] | 0 [0, 0] | 0 [0, 0] |
| fastapi | fixture-page | sat256 | 0 / 3 | 2,156.56 [2,059.62, 2,236.29] | 2,157.23 [2,060.39, 2,236.89] | 40 [36, 46] | 0 [0, 0] |
| fastapi | api-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| fastapi | api-page | sat64 | 3 / 0 | 254.48 [235.39, 283.20] | 254.48 [235.39, 283.20] | 0 [0, 0] | 0 [0, 0] |
| fastapi | api-page | sat256 | 0 / 3 | 197.81 [179.99, 203.14] | 197.93 [180.09, 203.19] | 6 [3, 7] | 0 [0, 0] |
| axum-maud | fixture-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| axum-maud | fixture-page | sat64 | 3 / 0 | 24,135.70 [23,520.32, 25,445.74] | 24,135.70 [23,520.32, 25,445.74] | 0 [0, 0] | 0 [0, 0] |
| axum-maud | fixture-page | sat256 | 3 / 0 | 21,210.32 [19,033.58, 23,093.16] | 21,210.32 [19,033.58, 23,093.16] | 0 [0, 0] | 0 [0, 0] |
| axum-maud | api-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| axum-maud | api-page | sat64 | 3 / 0 | 8,191.72 [7,603.11, 8,954.24] | 8,191.72 [7,603.11, 8,954.24] | 0 [0, 0] | 0 [0, 0] |
| axum-maud | api-page | sat256 | 3 / 0 | 7,254.82 [6,963.12, 8,186.62] | 7,254.82 [6,963.12, 8,186.62] | 0 [0, 0] | 0 [0, 0] |
| drogon | fixture-page | fixed | 3 / 0 | 150.01 [150.00, 150.01] | 150.01 [150.00, 150.01] | 0 [0, 0] | 0 [0, 0] |
| drogon | fixture-page | sat64 | 3 / 0 | 17,598.73 [17,552.75, 18,446.53] | 17,598.73 [17,552.75, 18,446.53] | 0 [0, 0] | 0 [0, 0] |
| drogon | fixture-page | sat256 | 3 / 0 | 16,401.91 [16,101.01, 18,333.30] | 16,401.91 [16,101.01, 18,333.30] | 0 [0, 0] | 0 [0, 0] |
| drogon | api-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| drogon | api-page | sat64 | 3 / 0 | 5,280.47 [5,023.05, 5,368.29] | 5,280.47 [5,023.05, 5,368.29] | 0 [0, 0] | 0 [0, 0] |
| drogon | api-page | sat256 | 3 / 0 | 4,938.60 [4,487.38, 5,295.66] | 4,938.60 [4,487.38, 5,295.66] | 0 [0, 0] | 0 [0, 0] |
| gin | fixture-page | fixed | 3 / 0 | 150.00 [150.00, 150.01] | 150.00 [150.00, 150.01] | 0 [0, 0] | 0 [0, 0] |
| gin | fixture-page | sat64 | 3 / 0 | 10,764.23 [9,796.02, 11,698.85] | 10,764.23 [9,796.02, 11,698.85] | 0 [0, 0] | 0 [0, 0] |
| gin | fixture-page | sat256 | 3 / 0 | 9,881.69 [9,759.29, 10,901.37] | 9,881.69 [9,759.29, 10,901.37] | 0 [0, 0] | 0 [0, 0] |
| gin | api-page | fixed | 3 / 0 | 150.00 [150.00, 150.01] | 150.00 [150.00, 150.01] | 0 [0, 0] | 0 [0, 0] |
| gin | api-page | sat64 | 3 / 0 | 4,141.43 [3,725.90, 4,179.43] | 4,141.43 [3,725.90, 4,179.43] | 0 [0, 0] | 0 [0, 0] |
| gin | api-page | sat256 | 3 / 0 | 3,953.32 [3,815.39, 4,301.82] | 3,953.32 [3,815.39, 4,301.82] | 0 [0, 0] | 0 [0, 0] |
| proa | fixture-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| proa | fixture-page | sat64 | 3 / 0 | 18,651.70 [17,280.49, 21,437.57] | 18,651.70 [17,280.49, 21,437.57] | 0 [0, 0] | 0 [0, 0] |
| proa | fixture-page | sat256 | 3 / 0 | 17,246.82 [15,951.96, 17,824.73] | 17,246.82 [15,951.96, 17,824.73] | 0 [0, 0] | 0 [0, 0] |
| proa | api-page | fixed | 3 / 0 | 150.01 [150.01, 150.01] | 150.01 [150.01, 150.01] | 0 [0, 0] | 0 [0, 0] |
| proa | api-page | sat64 | 3 / 0 | 7,218.96 [6,918.04, 7,562.69] | 7,218.96 [6,918.04, 7,562.69] | 0 [0, 0] | 0 [0, 0] |
| proa | api-page | sat256 | 3 / 0 | 6,748.65 [6,422.62, 6,809.94] | 6,748.65 [6,422.62, 6,809.94] | 0 [0, 0] | 0 [0, 0] |

## Cold start and memory

Cold start is Docker-host wall time from container start to the first complete HTTP 200 before readiness or warmup. It excludes image build, download, and container creation. Memory is the peak sampled container memory during each load pass. Every cell is the median [minimum, maximum] of three passes.

### In-memory fixture

| Framework | Cold start, ms | Peak MiB at 150 req/s | Peak MiB at 64 users | Peak MiB at 256 users |
|---|---:|---:|---:|---:|
| corten | 239 [225, 256] | 7.72 [7.69, 7.72] | 9.43 [9.17, 9.66] | 12.17 [11.88, 12.35] |
| aspnet | 994 [962, 1,008] | 63.69 [63.57, 63.80] | 67.90 [67.45, 68.08] | 70.25 [69.55, 70.79] |
| express (ineligible) | 500 [481, 546] | 62.39 [62.16, 66.35] | 66.19 [65.64, 70.78] | 67.67 [67.48, 71.55] |
| fastapi (ineligible) | 1,743 [1,663, 2,039] | 71.23 [71.15, 71.61] | 72.20 [71.78, 72.61] | 73.26 [73.18, 73.75] |
| axum-maud | 235 [229, 244] | 10.95 [10.73, 10.96] | 12.34 [12.28, 12.35] | 15.75 [15.52, 15.84] |
| drogon | 297 [278, 303] | 7.97 [7.96, 8.18] | 9.76 [9.73, 10.01] | 11.21 [11.20, 11.37] |
| gin | 249 [239, 267] | 18.64 [18.63, 18.88] | 15.18 [15.18, 17.84] | 24.24 [24.14, 24.39] |
| proa | 224 [219, 239] | 11.50 [11.33, 11.57] | 13.48 [13.22, 13.55] | 16.82 [16.78, 17.02] |

### HTTP-backed data

| Framework | Cold start, ms | Peak MiB at 150 req/s | Peak MiB at 64 users | Peak MiB at 256 users |
|---|---:|---:|---:|---:|
| corten | 223 [205, 242] | 7.11 [6.91, 7.18] | 10.18 [9.63, 11.22] | 28.60 [26.28, 29.24] |
| aspnet | 916 [886, 934] | 64.02 [63.58, 65.64] | 69.19 [67.16, 71.50] | 89.37 [88.43, 91.02] |
| express (ineligible) | 489 [481, 494] | 78.46 [75.27, 80.47] | 82.68 [81.16, 85.39] | 97.40 [89.72, 98.20] |
| fastapi (ineligible) | 1,766 [1,632, 1,769] | 59.70 [59.69, 59.76] | 59.88 [59.76, 60.27] | 67.37 [66.91, 67.46] |
| axum-maud | 225 [216, 228] | 10.49 [10.48, 10.73] | 13.40 [13.19, 14.18] | 30.90 [30.54, 32.35] |
| drogon | 247 [232, 273] | 6.92 [6.86, 7.16] | 9.20 [9.00, 9.23] | 14.57 [14.13, 14.99] |
| gin | 238 [207, 253] | 14.64 [14.58, 14.69] | 13.54 [13.20, 13.66] | 29.37 [29.01, 30.42] |
| proa | 245 [218, 277] | 11.01 [10.86, 11.03] | 13.69 [13.50, 14.31] | 31.52 [29.55, 35.66] |

## Corten efficiency at 64 users

p95 is the median of per-pass p95s, not a pooled percentile.

| Source | Requests / CPU-second | Sampled CPU % | p95, ms |
|---|---:|---:|---:|
| In-memory fixture | 27,215 [26,017, 29,664] | 101.3 [101.1, 101.5] | 2.98 [2.76, 3.11] |
| HTTP-backed data | 8,922 [8,015, 9,268] | 101.4 [101.3, 101.5] | 9.88 [9.31, 10.49] |

## Limits

This measures the scoped lean catalog page, not browser render time, build cost, instruction counts, or overload resistance beyond these phases. Compare like phases from the same source. Frameworks with failed phases are not ranked, even in their passing phases.
