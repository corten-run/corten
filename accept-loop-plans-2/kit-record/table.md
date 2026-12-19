## What a request costs: `da83629d9` against `2f2f139a9`

**Declared measured: these counts are reported and decide nothing.** As counted they would pass. Read from the description: `Request path: measured`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,062 | 13,064 | +2 | +0.015% | 13062 13061 13062 (0.8 s; others 0 in 1) | 13064 13064 13064 (0.7 s; others 0 in 1) |  |
| `post` | 10,966 | 10,969 | +3 | +0.027% | 10966 10967 10966 (0.6 s; others 0 in 1) | 10969 10969 10969 (0.7 s; others 0 in 1) |  |
| `post-absolute` | 13,779 | 13,782 | +3 | +0.022% | 13779 13779 13779 (0.7 s; others 0 in 1) | 13782 13782 13782 (0.7 s; others 0 in 1) |  |
| `unstaged` | 9,930 | 9,933 | +3 | +0.030% | 9931 9930 9930 (0.7 s; others 0 in 1) | 9933 9933 9933 (0.7 s; others 0 in 1) |  |
| `pipeline` | 8,649 | 8,652 | +3 | +0.035% | 8649 8649 8649 (0.7 s; others 0 in 1) | 8652 8652 8652 (0.7 s; others 0 in 1) |  |
| `text` | 14,137 | 14,139 | +2 | +0.014% | 14137 14137 14137 (0.6 s; others 0 in 1) | 14140 14139 14139 (0.5 s; others 0 in 1) |  |
| `page` | 27,339 | 27,342 | +3 | +0.011% | 27339 27339 27339 (0.7 s; others 0 in 1) | 27342 27341 27342 (0.7 s; others 0 in 1) |  |
| `page-prose` | 19,514 | 19,516 | +2 | +0.010% | 19514 19514 19514 (0.8 s; others 0 in 1) | 19516 19516 19516 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,020 | 32,024 | +4 | +0.012% | 32020 32020 32021 (0.8 s; others 0 in 1) | 32024 32024 32023 (0.8 s; others 0 in 1) |  |
| `prefill-f32` | 19,210 | 19,213 | +3 | +0.016% | 19210 19210 19210 (0.7 s; others 0 in 1) | 19213 19213 19213 (0.6 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,250 | 19,253 | +3 | +0.016% | 19250 19250 19250 (0.7 s; others 0 in 1) | 19253 19252 19253 (0.7 s; others 0 in 1) |  |
| `prefill-f64` | 20,074 | 20,076 | +2 | +0.010% | 20074 20074 20073 (0.6 s; others 0 in 1) | 20076 20076 20076 (0.6 s; others 0 in 1) |  |
| `get-browser` | 19,595 | 19,598 | +3 | +0.015% | 19595 19594 19595 (0.8 s; others 0 in 1) | 19598 19598 19598 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,202 | 22,205 | +3 | +0.014% | 22202 22202 22202 (0.8 s; others 0 in 1) | 22205 22205 22205 (0.7 s; others 0 in 1) |  |
| `page-browser` | 205,808 | 205,829 | +21 | +0.010% | 205809 205808 205808 (1.3 s; others 255 in 1) | 205829 205829 205830 (1.3 s; others 236 in 1) |  |
| `get-any` | 12,977 | 12,980 | +3 | +0.023% | 12977 12978 12977 (0.8 s; others 0 in 1) | 12980 12980 12980 (0.7 s; others 0 in 1) |  |
| `unstaged-any` | 9,847 | 9,850 | +3 | +0.030% | 9847 9847 9847 (0.7 s; others 0 in 1) | 9850 9849 9850 (0.7 s; others 0 in 1) |  |
| `get-any-last` | 19,768 | 19,770 | +2 | +0.010% | 19768 19768 19767 (0.8 s; others 0 in 1) | 19770 19770 19770 (0.7 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,397 | 15,400 | +3 | +0.019% | 15397 15397 15397 (0.6 s; others 0 in 1) | 15400 15400 15400 (0.7 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,991 | 9,994 | +3 | +0.030% | 9991 9991 9991 (0.7 s; others 0 in 1) | 9994 9994 9994 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,945 | 22,948 | +3 | +0.013% | 22945 22945 22945 (0.7 s; others 0 in 1) | 22948 22948 22948 (0.7 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,089 | 23,092 | +3 | +0.013% | 23089 23089 23089 (0.6 s; others 0 in 1) | 23092 23092 23092 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,854 | 9,857 | +3 | +0.030% | 9854 9854 9854 (0.7 s; others 0 in 1) | 9857 9857 9857 (0.6 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,994 | 9,997 | +3 | +0.030% | 9994 9994 9993 (0.7 s; others 0 in 1) | 9997 9996 9997 (0.7 s; others 0 in 1) |  |
| `unstaged-fields` | 12,035 | 12,038 | +3 | +0.025% | 12035 12035 12035 (0.6 s; others 0 in 1) | 12038 12038 12038 (0.6 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,306 | 9,309 | +3 | +0.032% | 9306 9306 9306 (0.7 s; others 0 in 1) | 9309 9309 9309 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,027 | 8,030 | +3 | +0.037% | 8026 8027 8027 (0.6 s; others 0 in 1) | 8030 8030 8030 (0.6 s; others 0 in 1) |  |
| `media` | 14,030 | 14,033 | +3 | +0.021% | 14031 14030 14030 (0.8 s; others 0 in 1) | 14033 14033 14033 (0.7 s; others 0 in 1) |  |
| `media-stream` | 16,353 | 16,356 | +3 | +0.018% | 16353 16353 16353 (0.6 s; others 0 in 1) | 16355 16356 16356 (0.8 s; others 0 in 1) |  |
| `json` | 14,394 | 14,396 | +2 | +0.014% | 14394 14394 14393 (0.6 s; others 0 in 1) | 14396 14396 14396 (0.6 s; others 0 in 1) |  |
| `json-prose` | 20,673 | 20,676 | +3 | +0.015% | 20673 20673 20673 (0.6 s; others 0 in 1) | 20676 20676 20676 (0.5 s; others 0 in 1) |  |
| `json-read-host` | 8,379 | 8,381 | +2 | +0.024% | 8379 8379 8379 (0.7 s; others 0 in 1) | 8381 8381 8381 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,874 | 9,876 | +2 | +0.020% | 9873 9874 9874 (0.7 s; others 0 in 1) | 9876 9876 9876 (0.7 s; others 0 in 1) |  |
| `json-read-nginx` | 11,044 | 11,047 | +3 | +0.027% | 11043 11044 11044 (0.6 s; others 0 in 1) | 11047 11047 11047 (0.7 s; others 0 in 1) |  |
| `json-read-node` | 13,252 | 13,254 | +2 | +0.015% | 13252 13252 13252 (0.7 s; others 0 in 1) | 13254 13254 13254 (0.7 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,231 | 14,233 | +2 | +0.014% | 14231 14231 14231 (0.7 s; others 0 in 1) | 14234 14233 14233 (0.6 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,589 | 18,589 | 0 | 0.000% | 18589 18589 18589 (0.7 s; others 0 in 1) | 18589 18589 18590 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 16,269 | 16,271 | +2 | +0.012% | 16269 16269 16268 (0.6 s; others 0 in 1) | 16271 16271 16271 (0.6 s; others 0 in 1) |  |
| `json-read-corten` | 16,316 | 16,319 | +3 | +0.018% | 16316 16316 16316 (0.7 s; others 0 in 1) | 16319 16319 16319 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 15,844 | 15,847 | +3 | +0.019% | 15844 15844 15844 (0.6 s; others 0 in 1) | 15847 15847 15848 (0.6 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 16,899 | 16,902 | +3 | +0.018% | 16899 16899 16899 (0.6 s; others 0 in 1) | 16902 16902 16902 (0.7 s; others 0 in 1) |  |
| `json-read-api-key` | 14,553 | 14,554 | +1 | +0.007% | 14553 14553 14553 (0.6 s; others 0 in 1) | 14554 14554 14554 (0.6 s; others 0 in 1) |  |
| `json-read-wide` | 20,638 | 20,640 | +2 | +0.010% | 20638 20638 20637 (0.5 s; others 0 in 1) | 20640 20640 20641 (0.7 s; others 0 in 1) |  |
| `json-write` | 10,904 | 10,907 | +3 | +0.028% | 10904 10904 10904 (0.7 s; others 0 in 1) | 10906 10907 10907 (0.6 s; others 0 in 1) |  |
| `json-write-origin` | 13,460 | 13,463 | +3 | +0.022% | 13460 13460 13461 (0.7 s; others 0 in 1) | 13464 13463 13463 (0.8 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,008 | 18,976 | -32 | -0.168% | 19009 19008 19008 (0.8 s; others 0 in 1) | 18976 18976 18976 (0.8 s; others 0 in 1) |  |
| `json-write-cookie` | 11,564 | 11,567 | +3 | +0.026% | 11564 11564 11564 (0.7 s; others 0 in 1) | 11567 11567 11567 (0.6 s; others 0 in 1) |  |
| `json-write-api-key` | 17,516 | 17,520 | +4 | +0.023% | 17516 17516 17516 (0.7 s; others 0 in 1) | 17519 17520 17520 (0.8 s; others 0 in 1) |  |
| `json-write-browser` | 25,109 | 25,112 | +3 | +0.012% | 25110 25109 25109 (0.7 s; others 0 in 1) | 25112 25112 25112 (0.6 s; others 0 in 1) |  |
| `json-value` | 417,584 | 417,588 | +4 | +0.001% | 417614 417584 417583 (2.8 s; others 727 in 1) | 417589 417588 417587 (1.8 s; others 236 in 1) |  |
| `post-fields` | 17,294 | 17,297 | +3 | +0.017% | 17294 17294 17294 (0.6 s; others 0 in 1) | 17297 17297 17296 (0.6 s; others 0 in 1) |  |
| `post-api-key` | 17,550 | 17,553 | +3 | +0.017% | 17550 17550 17550 (0.6 s; others 0 in 1) | 17553 17553 17553 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,149 | 17,152 | +3 | +0.017% | 17149 17149 17149 (0.6 s; others 0 in 1) | 17152 17152 17152 (0.7 s; others 0 in 1) |  |
| `cookie-path` | 18,033 | 18,036 | +3 | +0.017% | 18033 18033 18033 (0.6 s; others 0 in 1) | 18036 18036 18036 (0.6 s; others 0 in 1) |  |
| `redirect-target` | 19,977 | 19,980 | +3 | +0.015% | 19977 19977 19977 (0.7 s; others 0 in 1) | 19980 19980 19979 (0.6 s; others 0 in 1) |  |
| `rebuilt-json` | 15,075 | 15,078 | +3 | +0.020% | 15075 15075 15075 (0.7 s; others 0 in 1) | 15078 15078 15077 (0.6 s; others 0 in 1) |  |
| `static-get` | 19,842 | 19,845 | +3 | +0.015% | 19842 19842 19842 (0.6 s; others 0 in 1) | 19848 19845 19845 (0.7 s; others 0 in 1) |  |
| `static-range` | 21,108 | 21,111 | +3 | +0.014% | 21109 21108 21108 (0.7 s; others 0 in 1) | 21114 21111 21111 (0.7 s; others 0 in 1) |  |
| `static-match-range` | 22,522 | 22,524 | +2 | +0.009% | 22522 22522 22522 (0.7 s; others 0 in 1) | 22524 22524 22524 (0.8 s; others 0 in 1) |  |
| `static-stale-range` | 22,543 | 22,546 | +3 | +0.013% | 22546 22543 22543 (0.6 s; others 0 in 1) | 22549 22546 22546 (0.6 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,701 | 22,704 | +3 | +0.013% | 22701 22701 22701 (0.7 s; others 0 in 1) | 22704 22704 22704 (0.7 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,264 | 23,267 | +3 | +0.013% | 23264 23264 23261 (0.6 s; others 0 in 1) | 23267 23267 23267 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 18,423 | 18,425 | +2 | +0.011% | 18423 18426 18423 (0.8 s; others 0 in 1) | 18425 18425 18425 (0.7 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,039 | 19,041 | +2 | +0.011% | 19039 19036 19039 (0.7 s; others 0 in 1) | 19042 19039 19041 (0.7 s; others 0 in 1) |  |
| `static-304-zstd` | 20,199 | 20,201 | +2 | +0.010% | 20201 20199 20199 (0.6 s; others 0 in 1) | 20204 20201 20201 (0.8 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,208 | 22,212 | +4 | +0.018% | 22208 22208 22208 (0.7 s; others 0 in 1) | 22212 22212 22212 (0.7 s; others 0 in 1) |  |
| `screen-json` | 18,725 | 18,728 | +3 | +0.016% | 18725 18725 18725 (0.7 s; others 0 in 1) | 18728 18728 18728 (0.6 s; others 0 in 1) |  |
| `post-chunked` | 20,134 | 20,140 | +6 | +0.030% | 20134 20134 20134 (0.6 s; others 0 in 1) | 20139 20140 20140 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,934 | 46,961 | +27 | +0.058% | 46934 46934 46934 (0.7 s; others 0 in 1) | 46961 46961 46961 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,106 | 15,109 | +3 | +0.020% | 15106 15106 15106 (0.7 s; others 0 in 1) | 15109 15109 15109 (0.6 s; others 0 in 1) |  |
| `options-star` | 15,068 | 15,071 | +3 | +0.020% | 15068 15068 15068 (0.7 s; others 0 in 1) | 15071 15071 15071 (0.7 s; others 0 in 1) |  |
| `connect-tunnel` | 20,505 | 19,282 | -1,223 | -5.964% | 20505 20496 20511 (2.1 s; others 130300 in 1; serving + others per window; warm/count watch frees: 20374649 + 130300; 240/1000, 20365868 + 130290; 240/1000, 20380860 + 130292; 240/1000) | 19387 19230 19282 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 19256773 + 130291; 240/1000, 19099521 + 130291; 240/1000, 19151513 + 130291; 240/1000) |  |
| `connect-portless` | 20,673 | 19,399 | -1,274 | -6.163% | 20692 20673 20668 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20561659 + 130291; 240/1000, 20542696 + 130291; 240/1000, 20537229 + 130292; 240/1000) | 19418 19394 19399 (2.1 s; others 130300 in 1; serving + others per window; warm/count watch frees: 19287368 + 130290; 240/1000, 19263806 + 130291; 240/1000, 19269172 + 130300; 240/1000) |  |
| `empty-leading-lines` | 14,650 | 13,379 | -1,271 | -8.676% | 14650 14651 14635 (4.2 s; others 135889 in 1; serving + others per window; warm/count watch frees: 14514155 + 135889; 240/1000, 14514860 + 135834; 240/1000, 14504256 + 130734; 240/1000) | 13403 13370 13379 (4.1 s; others 137597 in 1; serving + others per window; warm/count watch frees: 13272342 + 130682; 240/1000, 13232815 + 136896; 240/1000, 13241011 + 137597; 240/1000) |  |
| `long-method-head` | 22,345 | 21,063 | -1,282 | -5.737% | 22345 22327 22349 (4.1 s; others 128254 in 1; serving + others per window; warm/count watch frees: 22216719 + 128224; 240/1000, 22199168 + 128254; 240/1000, 22221171 + 128199; 240/1000) | 21075 21063 21055 (4.0 s; others 128144 in 1; serving + others per window; warm/count watch frees: 20946641 + 128115; 240/1000, 20934597 + 128008; 240/1000, 20926867 + 128144; 240/1000) |  |
| `short-method-head` | 15,390 | 14,112 | -1,278 | -8.304% | 15393 15390 15385 (4.1 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15264349 + 128169; 240/1000, 15261624 + 128143; 240/1000, 15256685 + 128254; 240/1000) | 14126 14107 14112 (4.1 s; others 129786 in 1; serving + others per window; warm/count watch frees: 13997378 + 128224; 240/1000, 13978572 + 128199; 240/1000, 13982211 + 129786; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,627 | 43,363 | -1,264 | -2.832% | 44615 44627 44636 (5.2 s; others 153314 in 1; serving + others per window; warm/count watch frees: 44463729 + 151428; 240/1000, 44473824 + 153170; 240/1000, 44482427 + 153314; 240/1000) | 43366 43363 43343 (5.1 s; others 153259 in 1; serving + others per window; warm/count watch frees: 43212815 + 153075; 240/1000, 43209951 + 153115; 240/1000, 43190228 + 153259; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,624 | 43,361 | -1,263 | -2.830% | 44650 44624 44617 (5.0 s; others 153350 in 1; serving + others per window; warm/count watch frees: 44496746 + 153350; 240/1000, 44470851 + 153094; 240/1000, 44463386 + 153147; 240/1000) | 43374 43361 43356 (5.1 s; others 153297 in 1; serving + others per window; warm/count watch frees: 43220311 + 153297; 240/1000, 43208083 + 153275; 240/1000, 43202866 + 153130; 240/1000) |  |
| `many-request-fields` | 32,456 | 31,181 | -1,275 | -3.928% | 32464 32442 32456 (4.2 s; others 137745 in 1; serving + others per window; warm/count watch frees: 32332894 + 130739; 240/1000, 32311703 + 130678; 240/1000, 32318672 + 137745; 240/1000) | 31181 31167 31182 (4.1 s; others 137652 in 1; serving + others per window; warm/count watch frees: 31050306 + 130792; 240/1000, 31036469 + 130679; 240/1000, 31044216 + 137652; 240/1000) |  |
| `unstaged-any-long-split` | 31,417 | 31,429 | +12 | +0.038% | 31417 31417 31417 (3.9 s; others 1020 in 1) | 31429 31429 31429 (3.9 s; others 1020 in 1) |  |
| `close` | 23,144 | 21,875 | -1,269 | -5.483% | 23144 23144 23128 (2.0 s; others 136400 in 1; serving + others per window; warm/count watch frees: 23015396 + 128618; 240/1000, 23007496 + 136400; 240/1000, 22999561 + 128629; 240/1000) | 21893 21875 21868 (1.9 s; others 136411 in 1; serving + others per window; warm/count watch frees: 21756249 + 136400; 240/1000, 21738413 + 136400; 240/1000, 21732012 + 136411; 240/1000) |  |
| `switch` | 37,216 | 35,954 | -1,262 | -3.391% | 37224 37195 37216 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37087629 + 136449; 240/1000, 37058494 + 136449; 240/1000, 37079604 + 136449; 240/1000) | 35954 35923 35992 (2.1 s; others 136449 in 1; serving + others per window; warm/count watch frees: 35817164 + 136449; 240/1000, 35786601 + 136449; 240/1000, 35855540 + 136449; 240/1000) |  |
| `get-log` | 15,203 | 15,203 | 0 | 0.000% | 15203 15203 15202 (0.5 s; others 0 in 1) | 15203 15203 15203 (0.5 s; others 0 in 1) |  |
| `get-own` | 13,061 | 13,064 | +3 | +0.023% | 13061 13061 13061 (0.7 s; others 0 in 1) | 13064 13064 13064 (0.6 s; others 0 in 1) |  |
| `post-own` | 10,967 | 10,970 | +3 | +0.027% | 10966 10967 10967 (0.6 s; others 0 in 1) | 10970 10970 10969 (0.6 s; others 0 in 1) |  |
| `unstaged-own` | 9,930 | 9,933 | +3 | +0.030% | 9930 9930 9930 (0.6 s; others 0 in 1) | 9933 9933 9933 (0.6 s; others 0 in 1) |  |
| `pipeline-own` | 8,649 | 8,653 | +4 | +0.046% | 8649 8649 8649 (0.6 s; others 0 in 1) | 8653 8653 8653 (0.6 s; others 0 in 1) |  |
| `get-browser-own` | 19,595 | 19,598 | +3 | +0.015% | 19595 19595 19594 (0.7 s; others 0 in 1) | 19598 19598 19597 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 205,808 | 205,829 | +21 | +0.010% | 205808 205807 205808 (0.9 s; others 255 in 1) | 205829 205828 205829 (1.0 s; others 255 in 1) |  |
| `unstaged-any-long-own` | 22,946 | 22,949 | +3 | +0.013% | 22945 22946 22946 (0.6 s; others 0 in 1) | 22949 22949 22949 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,417 | 31,429 | +12 | +0.038% | 31417 31417 31417 (3.8 s; others 1020 in 1) | 31429 31429 31429 (3.8 s; others 1020 in 1) |  |
| `post-chunked-own` | 20,133 | 20,140 | +7 | +0.035% | 20133 20133 20133 (0.7 s; others 0 in 1) | 20139 20140 20140 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,934 | 46,961 | +27 | +0.058% | 46934 46935 46934 (0.8 s; others 0 in 1) | 46961 46961 46961 (0.7 s; others 0 in 1) |  |
| `close-own` | 23,134 | 21,865 | -1,269 | -5.485% | 23160 23134 23132 (2.0 s; others 128628 in 1; serving + others per window; warm/count watch frees: 23031265 + 128628; 240/1000, 23005074 + 128619; 240/1000, 23003522 + 128628; 240/1000) | 21877 21861 21865 (2.0 s; others 136410 in 1; serving + others per window; warm/count watch frees: 21740174 + 136409; 240/1000, 21724319 + 136410; 240/1000, 21728330 + 136400; 240/1000) |  |
| `switch-own` | 37,211 | 35,939 | -1,272 | -3.418% | 37225 37211 37192 (2.0 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37088473 + 136448; 240/1000, 37074124 + 136449; 240/1000, 37055379 + 136449; 240/1000) | 35952 35939 35920 (2.1 s; others 136459 in 1; serving + others per window; warm/count watch frees: 35815739 + 136448; 240/1000, 35802262 + 136459; 240/1000, 35783441 + 136449; 240/1000) |  |
| `get-10-own` | 15,106 | 15,110 | +4 | +0.026% | 15106 15106 15106 (0.6 s; others 0 in 1) | 15110 15110 15109 (0.8 s; others 0 in 1) |  |
| `options-star-own` | 15,068 | 15,071 | +3 | +0.020% | 15068 15068 15068 (0.7 s; others 0 in 1) | 15071 15071 15071 (0.8 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,508 | 19,230 | -1,278 | -6.232% | 20528 20508 20502 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20397294 + 130291; 240/1000, 20377715 + 130291; 240/1000, 20371382 + 130292; 240/1000) | 19249 19226 19230 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 19118330 + 130291; 240/1000, 19095514 + 130301; 240/1000, 19099345 + 130301; 240/1000) |  |
| `connect-portless-own` | 20,661 | 19,452 | -1,209 | -5.852% | 20687 20661 20661 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20556877 + 130290; 240/1000, 20530935 + 130291; 240/1000, 20530944 + 130291; 240/1000) | 19472 19400 19452 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 19341235 + 130301; 240/1000, 19269801 + 130291; 240/1000, 19321371 + 130291; 240/1000) |  |
| `empty-leading-lines-own` | 14,642 | 13,383 | -1,259 | -8.599% | 14653 14642 14640 (4.1 s; others 130789 in 1; serving + others per window; warm/count watch frees: 14521878 + 130789; 240/1000, 14511452 + 130681; 240/1000, 14508833 + 130679; 240/1000) | 13383 13362 13388 (4.1 s; others 137653 in 1; serving + others per window; warm/count watch frees: 13252034 + 130734; 240/1000, 13231666 + 130734; 240/1000, 13250677 + 137653; 240/1000) |  |
| `long-method-head-own` | 22,336 | 21,066 | -1,270 | -5.686% | 22350 22334 22336 (4.2 s; others 129731 in 1; serving + others per window; warm/count watch frees: 22221499 + 128169; 240/1000, 22204237 + 129676; 240/1000, 22206287 + 129731; 240/1000) | 21070 21052 21066 (4.1 s; others 128200 in 1; serving + others per window; warm/count watch frees: 20941318 + 128200; 240/1000, 20923608 + 128199; 240/1000, 20937868 + 128144; 240/1000) |  |
| `short-method-head-own` | 15,394 | 14,118 | -1,276 | -8.289% | 15389 15395 15394 (4.0 s; others 128199 in 1; serving + others per window; warm/count watch frees: 15260656 + 128169; 240/1000, 15266670 + 128199; 240/1000, 15265927 + 128144; 240/1000) | 14118 14118 14105 (4.3 s; others 129867 in 1; serving + others per window; warm/count watch frees: 13988147 + 129867; 240/1000, 13989765 + 128144; 240/1000, 13976289 + 128254; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,641 | 43,377 | -1,264 | -2.831% | 44646 44610 44641 (5.1 s; others 153319 in 1; serving + others per window; warm/count watch frees: 44493169 + 153319; 240/1000, 44456937 + 153079; 240/1000, 44487784 + 153170; 240/1000) | 43397 43350 43377 (5.1 s; others 153338 in 1; serving + others per window; warm/count watch frees: 43243356 + 153248; 240/1000, 43196295 + 153295; 240/1000, 43224091 + 153338; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,647 | 43,377 | -1,270 | -2.845% | 44643 44649 44647 (5.2 s; others 153331 in 1; serving + others per window; warm/count watch frees: 44489713 + 153111; 240/1000, 44495370 + 153331; 240/1000, 44494085 + 153283; 240/1000) | 43384 43377 43358 (5.1 s; others 153315 in 1; serving + others per window; warm/count watch frees: 43231139 + 153259; 240/1000, 43223579 + 153315; 240/1000, 43204538 + 153302; 240/1000) |  |
| `many-request-fields-own` | 32,460 | 31,176 | -1,284 | -3.956% | 32451 32473 32460 (4.1 s; others 137541 in 1; serving + others per window; warm/count watch frees: 32319902 + 130683; 240/1000, 32341828 + 130840; 240/1000, 32322545 + 137541; 240/1000) | 31180 31176 31172 (4.1 s; others 136897 in 1; serving + others per window; warm/count watch frees: 31048856 + 130789; 240/1000, 31044923 + 130734; 240/1000, 31034663 + 136897; 240/1000) |  |
| `json-compressed-own` | 102,122 | 102,125 | +3 | +0.003% | 102122 102122 102122 (1.0 s; others 255 in 1) | 102125 102125 102125 (1.1 s; others 255 in 1) |  |
| `get-handed-own` | 13,062 | 13,064 | +2 | +0.015% | 13062 13061 13062 (0.8 s; others 0 in 1) | 13064 13064 13064 (0.8 s; others 0 in 1) |  |
| `get-10-log-own` | 17,310 | 17,310 | 0 | 0.000% | 17310 17310 17310 (0.8 s; others 0 in 1) | 17310 17310 17311 (0.8 s; others 0 in 1) |  |
| `reset-own` | 23,345 | 22,146 | -1,199 | -5.136% | 23301 23345 23364 (2.9 s; others 152991 in 1; serving + others per window; warm/count watch frees: 23148004 + 152918; 240/1000, 23192137 + 152991; 240/1000, 23212745 + 151523; 240/1000) | 22146 22167 22056 (3.1 s; others 152964 in 1; serving + others per window; warm/count watch frees: 21994316 + 152086; 240/1000, 22015346 + 151450; 240/1000, 21903430 + 152964; 240/1000) |  |
| `unsendable-head-own` | 16,660 | 15,378 | -1,282 | -7.695% | 16660 16641 16660 (1.9 s; others 130423 in 1; serving + others per window; warm/count watch frees: 16529502 + 130423; 240/1000, 16510494 + 130423; 240/1000, 16529435 + 130412; 240/1000) | 15391 15378 15374 (1.9 s; others 130423 in 1; serving + others per window; warm/count watch frees: 15260155 + 130423; 240/1000, 15247371 + 130210; 240/1000, 15243502 + 130210; 240/1000) |  |
| `quiet-timeout-own` | 29,425 | 28,139 | -1,286 | -4.370% | 29430 29404 29425 (7.2 s; others 310592 in 1; serving + others per window; warm/count watch frees: 29121997 + 307819; 240/1000, 29096398 + 307644; 240/1000, 29114118 + 310592; 240/1000) | 28139 28139 28141 (7.2 s; others 309400 in 1; serving + others per window; warm/count watch frees: 27830726 + 308394; 240/1000, 27829811 + 309400; 240/1000, 27833826 + 307608; 240/1000) |  |
| `quiet-timeout-10-own` | 26,199 | 24,917 | -1,282 | -4.893% | 26200 26199 26176 (7.2 s; others 308446 in 1; serving + others per window; warm/count watch frees: 25891427 + 308446; 240/1000, 25892303 + 307150; 240/1000, 25868662 + 306961; 240/1000) | 24930 24912 24917 (7.1 s; others 307511 in 1; serving + others per window; warm/count watch frees: 24622629 + 307322; 240/1000, 24604175 + 307465; 240/1000, 24609067 + 307511; 240/1000) |  |
| `idle-feed-own` | 33,903 | 32,626 | -1,277 | -3.767% | 33904 33894 33903 (3.9 s; others 137050 in 1; serving + others per window; warm/count watch frees: 33767075 + 137050; 240/1000, 33757622 + 136067; 240/1000, 33766426 + 136958; 240/1000) | 32626 32626 32627 (3.6 s; others 137047 in 1; serving + others per window; warm/count watch frees: 32489379 + 137047; 240/1000, 32488801 + 136828; 240/1000, 32489651 + 137010; 240/1000) |  |
| `half-close-reply-own` | 28,813 | 27,534 | -1,279 | -4.439% | 28823 28813 28780 (2.1 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28692189 + 130334; 240/1000, 28682230 + 130344; 240/1000, 28649342 + 130335; 240/1000) | 27551 27533 27534 (2.2 s; others 130345 in 1; serving + others per window; warm/count watch frees: 27420923 + 130334; 240/1000, 27402565 + 130344; 240/1000, 27404010 + 130345; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,093 | 26,106 | +13 | +0.050% | 26092 26093 26093 (task only; thread totals for context; 9.3 s; others 388896 in 1; serving + others per window; warm/count watch frees: 38558558 + 387633; 240/1000, 38533837 + 388896; 240/1000, 38520935 + 386866; 240/1000) | 26107 26106 26106 (task only; thread totals for context; 9.4 s; others 389451 in 1; serving + others per window; warm/count watch frees: 37317751 + 389441; 240/1000, 37286885 + 389135; 240/1000, 37267997 + 389451; 240/1000) |  |
| `closing-drain-own` | 25,967 | 24,790 | -1,177 | -4.533% | 26088 25949 25967 (1.9 s; others 136411 in 1; serving + others per window; warm/count watch frees: 25959066 + 128618; 240/1000, 25812225 + 136411; 240/1000, 25830596 + 136411; 240/1000) | 24793 24785 24790 (2.1 s; others 136411 in 1; serving + others per window; warm/count watch frees: 24656190 + 136411; 240/1000, 24648291 + 136409; 240/1000, 24653723 + 136411; 240/1000) |  |
| `body-reset-own` | 42,943 | 41,672 | -1,271 | -2.960% | 42943 42942 42943 (5.5 s; others 126335 in 1; serving + others per window; warm/count watch frees: 42816390 + 126335; 240/1000, 42816087 + 126297; 240/1000, 42816261 + 126272; 240/1000) | 41672 41672 41673 (5.7 s; others 126408 in 1; serving + others per window; warm/count watch frees: 41545941 + 126388; 240/1000, 41545955 + 126333; 240/1000, 41546643 + 126408; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,168 | 123,883 | -1,285 | -1.027% | 125214 125168 125155 (2.3 s; others 157677 in 1; serving + others per window; warm/count watch frees: 125061706 + 152604; 240/1000, 125015654 + 152795; 240/1000, 124997172 + 157677; 240/1000) | 123925 123883 123880 (2.3 s; others 157684 in 1; serving + others per window; warm/count watch frees: 123773841 + 151042; 240/1000, 123730474 + 152752; 240/1000, 123722466 + 157684; 240/1000) |  |
| `text-planned` | 8,807 | 8,811 | +4 | +0.045% | 8807 8807 8808 (0.7 s; others 0 in 1) | 8811 8811 8810 (0.7 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,468 | 9,471 | +3 | +0.032% | 9468 9468 9468 (0.7 s; others 0 in 1) | 9471 9471 9471 (0.7 s; others 0 in 1) |  |
| `words-deadline` | 10,505 | 10,512 | +7 | +0.067% | 10506 10505 10505 (0.8 s; others 0 in 1) | 10511 10512 10512 (0.8 s; others 0 in 1) |  |
| `words-compression` | 9,604 | 9,606 | +2 | +0.021% | 9604 9604 9604 (0.8 s; others 0 in 1) | 9607 9606 9606 (0.6 s; others 0 in 1) |  |
| `words-origins` | 8,808 | 8,810 | +2 | +0.023% | 8808 8808 8808 (0.7 s; others 0 in 1) | 8810 8810 8811 (0.7 s; others 0 in 1) |  |
| `words-error-pages` | 13,881 | 13,884 | +3 | +0.022% | 13881 13881 13881 (0.7 s; others 0 in 1) | 13884 13884 13884 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,218 | 6,216 | -2 | -0.032% | 6217 6218 6218 (0.7 s; others 0 in 1) | 6215 6216 6217 (0.7 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,631 | 10,630 | -1 | -0.009% | 10631 10631 10629 (0.7 s; others 0 in 1) | 10630 10631 10630 (0.6 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,500 | 7,500 | 0 | 0.000% | 7500 7500 7499 (0.6 s; others 0 in 1) | 7499 7500 7501 (0.6 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,703 | 11,704 | +1 | +0.009% | 11703 11702 11707 (0.7 s; others 0 in 1) | 11704 11705 11704 (0.7 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,218 | 6,218 | 0 | 0.000% | 6218 6216 6218 (0.6 s; others 0 in 1) | 6216 6218 6218 (0.7 s; others 0 in 1) |  |

### Allocations per request or connection

| Case | Base | Head | Difference | Percent | Base's calls | Head's calls | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `post` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `post-absolute` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `unstaged` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `pipeline` | 4.00 | 4.00 | 0 in 1,000 | 0.00% | 4,000 and 4,000 frees | 4,000 and 4,000 frees |  |
| `text` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `page` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `page-prose` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `page-public` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees | 18,000 and 18,000 frees |  |
| `prefill-f32` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `prefill-f32-exact` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `prefill-f64` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `get-browser` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `text-browser` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 11,000 frees | 11,000 and 11,000 frees |  |
| `page-browser` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees | 17,000 and 17,000 frees |  |
| `get-any` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `get-any-last` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any-last` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-any-name` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-any-long` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-any-encoded` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-any-short` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-subdomain` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-fields` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-hsts` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `pipeline-hsts` | 4.00 | 4.00 | 0 in 1,000 | 0.00% | 4,000 and 4,000 frees | 4,000 and 4,000 frees |  |
| `media` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `media-stream` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 15,000 frees | 15,000 and 15,000 frees |  |
| `json` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `json-prose` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 12,000 frees | 15,000 and 12,000 frees |  |
| `json-read-host` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-curl` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-nginx` | 4.00 | 4.00 | 0 in 1,000 | 0.00% | 4,000 and 4,000 frees | 4,000 and 4,000 frees |  |
| `json-read-node` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-node-auth` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-node-apikey` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 9,000 frees | 9,000 and 9,000 frees |  |
| `json-read-browser` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-corten` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-identity` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-browser-cookie` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `json-read-api-key` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 9,000 frees | 9,000 and 9,000 frees |  |
| `json-read-wide` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 9,000 frees | 9,000 and 9,000 frees |  |
| `json-write` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `json-write-origin` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `json-write-cross-site` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `json-write-cookie` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `json-write-api-key` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `json-write-browser` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 15,000 frees | 15,000 and 15,000 frees |  |
| `json-value` | 693.00 | 693.00 | 0 in 1,000 | 0.00% | 693,000 and 687,000 frees | 693,000 and 687,000 frees |  |
| `post-fields` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `post-api-key` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 11,000 frees | 11,000 and 11,000 frees |  |
| `post-coding` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `cookie-path` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `redirect-target` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 14,000 frees | 16,000 and 14,000 frees |  |
| `rebuilt-json` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `static-get` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `static-range` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `static-match-range` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `static-stale-range` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees | 16,000 and 16,000 frees |  |
| `static-match-range-pass` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `static-match-unsatisfiable` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees | 16,000 and 16,000 frees |  |
| `static-304-identity` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 11,000 frees | 11,000 and 11,000 frees |  |
| `static-304-identity-pass` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `static-304-zstd` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 11,000 frees | 11,000 and 11,000 frees |  |
| `static-304-zstd-pass` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `screen-json` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 11,000 frees | 11,000 and 11,000 frees |  |
| `post-chunked` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 6,000 frees | 9,000 and 6,000 frees |  |
| `post-chunked-extensions` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 6,000 frees | 9,000 and 6,000 frees |  |
| `get-10` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `options-star` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields` (per connection) | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte` (per connection) | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unstaged-any-long-split` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `close` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch` | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-log` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `get-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `post-own` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `unstaged-own` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `pipeline-own` | 4.00 | 4.00 | 0 in 1,000 | 0.00% | 4,000 and 4,000 frees | 4,000 and 4,000 frees |  |
| `get-browser-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `page-browser-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees | 17,000 and 17,000 frees |  |
| `unstaged-any-long-own` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-any-long-split-own` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `post-chunked-own` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 6,000 frees | 9,000 and 6,000 frees |  |
| `post-chunked-extensions-own` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 6,000 frees | 9,000 and 6,000 frees |  |
| `close-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch-own` | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-10-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `options-star-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `json-compressed-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 5,000 frees | 10,000 and 5,000 frees |  |
| `get-handed-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `get-10-log-own` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `reset-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unsendable-head-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-own` | 25.00 | 25.00 | 0 in 1,000 | 0.00% | 25,000 and 25,000 frees (allocations/frees: serving 25,000/24,000, others 0/1,000; warm/count watch frees 240/1000) | 25,000 and 25,000 frees (allocations/frees: serving 25,000/24,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-10-own` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `idle-feed-own` | 26.00 | 26.00 | 0 in 1,000 | 0.00% | 26,000 and 25,000 frees (allocations/frees: serving 26,000/24,000, others 0/1,000; warm/count watch frees 240/1000) | 26,000 and 25,000 frees (allocations/frees: serving 26,000/24,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `half-close-reply-own` | 25.00 | 25.00 | 0 in 1,000 | 0.00% | 25,000 and 25,000 frees (allocations/frees: serving 25,000/24,000, others 0/1,000; warm/count watch frees 240/1000) | 25,000 and 25,000 frees (allocations/frees: serving 25,000/24,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `abandoned-upload-cap-own` | 28.00 | 28.00 | 0 in 1,000 | 0.00% | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `closing-drain-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `body-reset-own` | 34.00 | 34.00 | 0 in 1,000 | 0.00% | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `stalled-offer-own` (per connection) | 111.00 | 111.00 | 0 in 1,000 | 0.00% | 111,000 and 109,000 frees (allocations/frees: serving 111,000/108,000, others 0/1,000; warm/count watch frees 240/1000) | 111,000 and 109,000 frees (allocations/frees: serving 111,000/108,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `text-planned` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `text-planned-cookie` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `words-deadline` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `words-compression` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `words-origins` | 3.00 | 3.00 | 0 in 1,000 | 0.00% | 3,000 and 3,000 frees | 3,000 and 3,000 frees |  |
| `words-error-pages` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |

### Memory idle connections hold

Each run's growth in allocator live bytes over its 5,000 connections, with resident growth in bytes in parentheses. Only live growth decides: a rise is allowed up to the larger of base's three span and four pages.

| Reading | Base's median | Head's median | Difference | Percent | Allowed | Base's runs | Head's runs | Rule |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,145,984) 30,698,400 (31,137,792) 30,698,400 (31,141,888) | 30,698,400 (31,141,888) 30,698,400 (31,145,984) 30,698,400 (31,141,888) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,192,832) 34,698,400 (35,201,024) | 34,698,400 (35,196,928) 34,698,400 (35,196,928) 34,698,400 (35,201,024) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,347,168 (8,826,880) 21,347,168 (8,818,688) | 21,347,168 (8,822,784) 21,347,168 (8,822,784) 21,347,168 (8,822,784) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,141,888) 30,698,400 (31,137,792) 30,698,400 (31,137,792) | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,137,792) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,196,928) 34,698,400 (35,196,928) | 34,698,400 (35,205,120) 34,698,400 (35,196,928) 34,698,400 (35,192,832) |  |
| before any byte, own_http1 on | 21,347,168 | 21,355,360 | +8,192 | +0.04% | 16,384 | 21,347,168 (8,802,304) 21,347,168 (8,814,592) 21,347,168 (8,822,784) | 21,355,360 (8,847,360) 21,355,360 (8,814,592) 21,347,168 (8,822,784) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9674752 before, 40820736 after, 31145984 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9658368 before, 40796160 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9629696 before, 40771584 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9580544 before, 40722432 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9617408 before, 40763392 after, 31145984 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9641984 before, 40783872 after, 31141888 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9510912 before, 44707840 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9646080 before, 44838912 after, 35192832 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9748480 before, 44949504 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9662464 before, 44859392 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9863168 before, 45060096 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9785344 before, 44986368 after, 35201024 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9539584 before, 18362368 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9555968 before, 18382848 after, 8826880 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9596928 before, 18415616 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9465856 before, 18288640 after, 8822784 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9478144 before, 18300928 after, 8822784 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9777152 before, 18599936 after, 8822784 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9490432 before, 40632320 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9674752 before, 40812544 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9506816 before, 40644608 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9588736 before, 40726528 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9564160 before, 40706048 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9625600 before, 40763392 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9682944 before, 44879872 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9752576 before, 44949504 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9629696 before, 44826624 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7041 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9629696 before, 44834816 after, 35205120 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9732096 before, 44929024 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9621504 before, 44814336 after, 35192832 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9486336 before, 18288640 after, 8802304 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9785344 before, 18599936 after, 8814592 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9551872 before, 18374656 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21355360 live bytes; resident 1769 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9625600 before, 18472960 after, 8847360 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21355360 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9695232 before, 18509824 after, 8814592 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9723904 before, 18546688 after, 8822784 grown, in 4096-byte pages)
```
