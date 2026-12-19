## What a request costs: `cf1e7957b` against `2f2f139a9`

**Passes as counted.** No case's instruction count rises by more than +0.5% of base's, no case's allocations rise, idle memory does not rise, and both builds gave every case its answer. Read from the description: `Request path: counted`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,061 | 13,061 | 0 | 0.000% | 13061 13061 13061 (0.6 s; others 0 in 1) | 13061 13061 13061 (0.7 s; others 0 in 1) |  |
| `post` | 10,967 | 10,966 | -1 | -0.009% | 10967 10967 10967 (0.6 s; others 0 in 1) | 10967 10966 10966 (0.6 s; others 0 in 1) |  |
| `post-absolute` | 13,778 | 13,778 | 0 | 0.000% | 13778 13778 13778 (0.5 s; others 0 in 1) | 13778 13778 13778 (0.6 s; others 0 in 1) |  |
| `unstaged` | 9,931 | 9,930 | -1 | -0.010% | 9931 9931 9931 (0.7 s; others 0 in 1) | 9930 9930 9930 (0.7 s; others 0 in 1) |  |
| `pipeline` | 8,649 | 8,650 | +1 | +0.012% | 8649 8649 8649 (0.6 s; others 0 in 1) | 8650 8650 8649 (0.5 s; others 0 in 1) |  |
| `text` | 14,137 | 14,136 | -1 | -0.007% | 14137 14137 14137 (0.6 s; others 0 in 1) | 14136 14136 14136 (0.6 s; others 0 in 1) |  |
| `page` | 27,338 | 27,338 | 0 | 0.000% | 27338 27338 27338 (0.6 s; others 0 in 1) | 27338 27338 27338 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,513 | 19,513 | 0 | 0.000% | 19513 19513 19514 (0.6 s; others 0 in 1) | 19513 19513 19514 (0.7 s; others 0 in 1) |  |
| `page-public` | 32,020 | 32,021 | +1 | +0.003% | 32020 32020 32021 (0.6 s; others 0 in 1) | 32021 32021 32021 (0.6 s; others 0 in 1) |  |
| `prefill-f32` | 19,210 | 19,210 | 0 | 0.000% | 19210 19210 19210 (0.7 s; others 0 in 1) | 19210 19210 19210 (0.6 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,250 | 19,250 | 0 | 0.000% | 19250 19250 19250 (0.6 s; others 0 in 1) | 19250 19250 19249 (0.5 s; others 0 in 1) |  |
| `prefill-f64` | 20,073 | 20,073 | 0 | 0.000% | 20073 20073 20073 (0.6 s; others 0 in 1) | 20073 20073 20073 (0.6 s; others 0 in 1) |  |
| `get-browser` | 19,594 | 19,594 | 0 | 0.000% | 19594 19594 19594 (0.7 s; others 0 in 1) | 19594 19594 19594 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,202 | 22,202 | 0 | 0.000% | 22202 22202 22202 (0.5 s; others 0 in 1) | 22202 22202 22202 (0.6 s; others 0 in 1) |  |
| `page-browser` | 205,785 | 205,846 | +61 | +0.030% | 205784 205785 205785 (0.9 s; others 0 in 1) | 205846 205847 205846 (1.0 s; others 255 in 1) |  |
| `get-any` | 12,977 | 12,977 | 0 | 0.000% | 12977 12977 12977 (0.7 s; others 0 in 1) | 12977 12977 12977 (0.6 s; others 0 in 1) |  |
| `unstaged-any` | 9,846 | 9,847 | +1 | +0.010% | 9846 9846 9846 (0.5 s; others 0 in 1) | 9847 9847 9846 (0.6 s; others 0 in 1) |  |
| `get-any-last` | 19,767 | 19,768 | +1 | +0.005% | 19767 19767 19767 (0.6 s; others 0 in 1) | 19767 19768 19768 (0.7 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,398 | 15,397 | -1 | -0.006% | 15398 15398 15398 (0.7 s; others 0 in 1) | 15397 15398 15397 (0.7 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,992 | 9,991 | -1 | -0.010% | 9991 9992 9992 (0.5 s; others 0 in 1) | 9992 9991 9991 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,945 | 22,945 | 0 | 0.000% | 22945 22945 22945 (0.7 s; others 0 in 1) | 22945 22945 22945 (0.6 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,089 | 23,089 | 0 | 0.000% | 23089 23089 23089 (0.7 s; others 0 in 1) | 23089 23089 23090 (0.6 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,854 | 9,854 | 0 | 0.000% | 9854 9854 9854 (0.6 s; others 0 in 1) | 9854 9854 9854 (0.5 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,994 | 9,993 | -1 | -0.010% | 9993 9994 9994 (0.7 s; others 0 in 1) | 9994 9993 9993 (0.5 s; others 0 in 1) |  |
| `unstaged-fields` | 12,035 | 12,035 | 0 | 0.000% | 12035 12035 12035 (0.5 s; others 0 in 1) | 12035 12035 12035 (0.6 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,306 | 9,306 | 0 | 0.000% | 9306 9307 9306 (0.7 s; others 0 in 1) | 9306 9306 9306 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,026 | 8,026 | 0 | 0.000% | 8026 8026 8026 (0.7 s; others 0 in 1) | 8026 8026 8026 (0.7 s; others 0 in 1) |  |
| `media` | 14,030 | 14,030 | 0 | 0.000% | 14030 14030 14030 (0.7 s; others 0 in 1) | 14030 14030 14030 (0.7 s; others 0 in 1) |  |
| `media-stream` | 16,353 | 16,352 | -1 | -0.006% | 16353 16353 16353 (0.7 s; others 0 in 1) | 16352 16352 16352 (0.6 s; others 0 in 1) |  |
| `json` | 14,393 | 14,393 | 0 | 0.000% | 14393 14393 14393 (0.6 s; others 0 in 1) | 14393 14393 14393 (0.5 s; others 0 in 1) |  |
| `json-prose` | 20,673 | 20,672 | -1 | -0.005% | 20673 20673 20673 (0.7 s; others 0 in 1) | 20673 20672 20672 (0.7 s; others 0 in 1) |  |
| `json-read-host` | 8,379 | 8,378 | -1 | -0.012% | 8379 8379 8379 (0.7 s; others 0 in 1) | 8378 8378 8378 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,873 | 9,874 | +1 | +0.010% | 9873 9873 9873 (0.7 s; others 0 in 1) | 9873 9874 9874 (0.6 s; others 0 in 1) |  |
| `json-read-nginx` | 11,044 | 11,043 | -1 | -0.009% | 11044 11044 11043 (0.6 s; others 0 in 1) | 11043 11043 11043 (0.5 s; others 0 in 1) |  |
| `json-read-node` | 13,251 | 13,251 | 0 | 0.000% | 13251 13251 13251 (0.6 s; others 0 in 1) | 13251 13251 13251 (0.7 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,231 | 14,230 | -1 | -0.007% | 14231 14231 14231 (0.6 s; others 0 in 1) | 14231 14230 14230 (0.5 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,588 | 18,588 | 0 | 0.000% | 18588 18588 18588 (0.6 s; others 0 in 1) | 18588 18588 18588 (0.6 s; others 0 in 1) |  |
| `json-read-browser` | 16,269 | 16,269 | 0 | 0.000% | 16269 16269 16269 (0.6 s; others 0 in 1) | 16269 16269 16269 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 16,316 | 16,316 | 0 | 0.000% | 16317 16316 16316 (0.6 s; others 0 in 1) | 16316 16316 16316 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 15,844 | 15,844 | 0 | 0.000% | 15844 15844 15844 (0.6 s; others 0 in 1) | 15844 15844 15845 (0.6 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 16,899 | 16,899 | 0 | 0.000% | 16899 16899 16899 (0.6 s; others 0 in 1) | 16899 16899 16898 (0.5 s; others 0 in 1) |  |
| `json-read-api-key` | 14,553 | 14,553 | 0 | 0.000% | 14553 14553 14553 (0.6 s; others 0 in 1) | 14553 14553 14553 (0.7 s; others 0 in 1) |  |
| `json-read-wide` | 20,637 | 20,638 | +1 | +0.005% | 20637 20637 20637 (0.6 s; others 0 in 1) | 20637 20638 20638 (0.5 s; others 0 in 1) |  |
| `json-write` | 10,904 | 10,903 | -1 | -0.009% | 10904 10904 10904 (0.5 s; others 0 in 1) | 10903 10903 10903 (0.6 s; others 0 in 1) |  |
| `json-write-origin` | 13,460 | 13,460 | 0 | 0.000% | 13460 13460 13460 (0.7 s; others 0 in 1) | 13460 13460 13460 (0.7 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,008 | 19,009 | +1 | +0.005% | 19008 19008 19008 (0.5 s; others 0 in 1) | 19009 19009 19009 (0.6 s; others 0 in 1) |  |
| `json-write-cookie` | 11,564 | 11,564 | 0 | 0.000% | 11565 11564 11564 (0.6 s; others 0 in 1) | 11564 11564 11564 (0.6 s; others 0 in 1) |  |
| `json-write-api-key` | 17,516 | 17,516 | 0 | 0.000% | 17516 17516 17516 (0.6 s; others 0 in 1) | 17516 17516 17516 (0.6 s; others 0 in 1) |  |
| `json-write-browser` | 25,109 | 25,109 | 0 | 0.000% | 25109 25109 25109 (0.6 s; others 0 in 1) | 25109 25109 25109 (0.7 s; others 0 in 1) |  |
| `json-value` | 417,584 | 417,584 | 0 | 0.000% | 417583 417584 417584 (1.6 s; others 236 in 1) | 417584 417583 417584 (1.7 s; others 255 in 1) |  |
| `post-fields` | 17,294 | 17,293 | -1 | -0.006% | 17294 17294 17294 (0.7 s; others 0 in 1) | 17293 17293 17293 (0.6 s; others 0 in 1) |  |
| `post-api-key` | 17,550 | 17,549 | -1 | -0.006% | 17550 17550 17550 (0.6 s; others 0 in 1) | 17549 17549 17549 (0.6 s; others 0 in 1) |  |
| `post-coding` | 17,148 | 17,149 | +1 | +0.006% | 17148 17148 17149 (0.5 s; others 0 in 1) | 17149 17149 17149 (0.6 s; others 0 in 1) |  |
| `cookie-path` | 18,033 | 18,033 | 0 | 0.000% | 18033 18033 18033 (0.7 s; others 0 in 1) | 18033 18033 18032 (0.5 s; others 0 in 1) |  |
| `redirect-target` | 19,977 | 19,976 | -1 | -0.005% | 19977 19977 19977 (0.6 s; others 0 in 1) | 19976 19976 19976 (0.7 s; others 0 in 1) |  |
| `rebuilt-json` | 15,074 | 15,074 | 0 | 0.000% | 15075 15074 15074 (0.5 s; others 0 in 1) | 15074 15074 15074 (0.6 s; others 0 in 1) |  |
| `static-get` | 19,842 | 19,840 | -2 | -0.010% | 19842 19842 19842 (0.6 s; others 0 in 1) | 19840 19840 19843 (0.7 s; others 0 in 1) |  |
| `static-range` | 21,108 | 21,108 | 0 | 0.000% | 21108 21108 21108 (0.7 s; others 0 in 1) | 21108 21108 21108 (0.7 s; others 0 in 1) |  |
| `static-match-range` | 22,522 | 22,521 | -1 | -0.004% | 22522 22522 22522 (0.7 s; others 0 in 1) | 22519 22521 22522 (0.8 s; others 0 in 1) |  |
| `static-stale-range` | 22,544 | 22,544 | 0 | 0.000% | 22547 22544 22544 (0.7 s; others 0 in 1) | 22547 22544 22543 (0.7 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,701 | 22,701 | 0 | 0.000% | 22701 22701 22701 (0.5 s; others 0 in 1) | 22700 22701 22701 (0.7 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,263 | 23,263 | 0 | 0.000% | 23263 23263 23263 (0.7 s; others 0 in 1) | 23263 23263 23263 (0.7 s; others 0 in 1) |  |
| `static-304-identity` | 18,422 | 18,422 | 0 | 0.000% | 18422 18422 18422 (0.6 s; others 0 in 1) | 18422 18422 18422 (0.6 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,036 | 19,039 | +3 | +0.016% | 19039 19036 19036 (0.6 s; others 0 in 1) | 19036 19039 19039 (0.8 s; others 0 in 1) |  |
| `static-304-zstd` | 20,199 | 20,198 | -1 | -0.005% | 20199 20199 20199 (0.7 s; others 0 in 1) | 20198 20198 20198 (0.7 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,208 | 22,209 | +1 | +0.005% | 22208 22208 22209 (0.7 s; others 0 in 1) | 22209 22209 22206 (0.6 s; others 0 in 1) |  |
| `screen-json` | 18,725 | 18,725 | 0 | 0.000% | 18725 18725 18725 (0.7 s; others 0 in 1) | 18725 18725 18725 (0.7 s; others 0 in 1) |  |
| `post-chunked` | 20,134 | 20,134 | 0 | 0.000% | 20133 20134 20134 (0.6 s; others 0 in 1) | 20134 20134 20132 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,934 | 46,934 | 0 | 0.000% | 46934 46934 46934 (0.7 s; others 0 in 1) | 46934 46934 46934 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,106 | 15,106 | 0 | 0.000% | 15106 15106 15106 (0.6 s; others 0 in 1) | 15106 15106 15106 (0.6 s; others 0 in 1) |  |
| `options-star` | 15,068 | 15,068 | 0 | 0.000% | 15068 15068 15068 (0.6 s; others 0 in 1) | 15068 15068 15068 (0.7 s; others 0 in 1) |  |
| `connect-tunnel` | 20,503 | 19,203 | -1,300 | -6.341% | 20535 20492 20503 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20404525 + 130291; 240/1000, 20361907 + 130301; 240/1000, 20372608 + 130290; 240/1000) | 19225 19201 19203 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 19094470 + 130301; 240/1000, 19070868 + 130301; 240/1000, 19072317 + 130291; 240/1000) |  |
| `connect-portless` | 20,667 | 19,375 | -1,292 | -6.252% | 20695 20667 20661 (2.1 s; others 130300 in 1; serving + others per window; warm/count watch frees: 20564855 + 130300; 240/1000, 20537191 + 130291; 240/1000, 20530919 + 130290; 240/1000) | 19394 19375 19371 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 19263468 + 130301; 240/1000, 19244518 + 130301; 240/1000, 19240441 + 130292; 240/1000) |  |
| `empty-leading-lines` | 14,644 | 13,351 | -1,293 | -8.830% | 14666 14644 14644 (4.1 s; others 130793 in 1; serving + others per window; warm/count watch frees: 14535357 + 130793; 240/1000, 14513319 + 130679; 240/1000, 14513410 + 130789; 240/1000) | 13351 13352 13332 (4.2 s; others 137858 in 1; serving + others per window; warm/count watch frees: 13220473 + 130734; 240/1000, 13213765 + 137858; 240/1000, 13196119 + 135834; 240/1000) |  |
| `long-method-head` | 22,342 | 21,027 | -1,315 | -5.886% | 22344 22342 22339 (4.1 s; others 129935 in 1; serving + others per window; warm/count watch frees: 22214189 + 129935; 240/1000, 22212391 + 129731; 240/1000, 22208962 + 129786; 240/1000) | 21042 21019 21027 (4.2 s; others 129731 in 1; serving + others per window; warm/count watch frees: 20913481 + 128144; 240/1000, 20891027 + 128254; 240/1000, 20896923 + 129731; 240/1000) |  |
| `short-method-head` | 15,392 | 14,085 | -1,307 | -8.491% | 15402 15387 15392 (4.0 s; others 128310 in 1; serving + others per window; warm/count watch frees: 15273401 + 128310; 240/1000, 15258921 + 128199; 240/1000, 15263726 + 128253; 240/1000) | 14102 14085 14076 (4.2 s; others 129731 in 1; serving + others per window; warm/count watch frees: 13974014 + 128114; 240/1000, 13955204 + 129731; 240/1000, 13947625 + 128254; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,652 | 43,326 | -1,326 | -2.970% | 44657 44652 44640 (5.2 s; others 153332 in 1; serving + others per window; warm/count watch frees: 44504122 + 153332; 240/1000, 44498919 + 153134; 240/1000, 44487223 + 153134; 240/1000) | 43351 43326 43320 (5.1 s; others 153295 in 1; serving + others per window; warm/count watch frees: 43197599 + 153058; 240/1000, 43172983 + 153295; 240/1000, 43167085 + 153295; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,639 | 43,337 | -1,302 | -2.917% | 44673 44636 44639 (5.1 s; others 153276 in 1; serving + others per window; warm/count watch frees: 44520187 + 153058; 240/1000, 44482613 + 153276; 240/1000, 44485932 + 153037; 240/1000) | 43337 43325 43344 (5.2 s; others 153295 in 1; serving + others per window; warm/count watch frees: 43185896 + 151427; 240/1000, 43171810 + 153057; 240/1000, 43190675 + 153295; 240/1000) |  |
| `many-request-fields` | 32,460 | 31,149 | -1,311 | -4.039% | 32461 32460 32440 (4.2 s; others 137598 in 1; serving + others per window; warm/count watch frees: 32329924 + 130793; 240/1000, 32322861 + 137598; 240/1000, 32308865 + 130789; 240/1000) | 31149 31146 31153 (4.2 s; others 137748 in 1; serving + others per window; warm/count watch frees: 31018061 + 130737; 240/1000, 31008577 + 137748; 240/1000, 31015258 + 137747; 240/1000) |  |
| `unstaged-any-long-split` | 31,417 | 31,417 | 0 | 0.000% | 31417 31417 31417 (3.8 s; others 1020 in 1) | 31417 31416 31417 (3.8 s; others 1020 in 1) |  |
| `close` | 23,142 | 21,826 | -1,316 | -5.687% | 23147 23142 23134 (1.8 s; others 136400 in 1; serving + others per window; warm/count watch frees: 23018593 + 128618; 240/1000, 23005138 + 136400; 240/1000, 23005615 + 128619; 240/1000) | 21864 21825 21826 (1.9 s; others 136411 in 1; serving + others per window; warm/count watch frees: 21727558 + 136400; 240/1000, 21688122 + 136400; 240/1000, 21689099 + 136411; 240/1000) |  |
| `switch` | 37,200 | 35,901 | -1,299 | -3.492% | 37232 37196 37200 (2.0 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37095621 + 136448; 240/1000, 37059949 + 136449; 240/1000, 37063966 + 136449; 240/1000) | 35931 35901 35899 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 35794528 + 136459; 240/1000, 35764569 + 136459; 240/1000, 35762263 + 136449; 240/1000) |  |
| `get-log` | 15,202 | 15,200 | -2 | -0.013% | 15202 15202 15202 (0.7 s; others 0 in 1) | 15200 15200 15200 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,061 | 13,061 | 0 | 0.000% | 13061 13061 13061 (0.7 s; others 0 in 1) | 13061 13061 13061 (0.7 s; others 0 in 1) |  |
| `post-own` | 10,967 | 10,966 | -1 | -0.009% | 10967 10967 10967 (0.7 s; others 0 in 1) | 10967 10966 10966 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,930 | 9,930 | 0 | 0.000% | 9930 9930 9930 (0.7 s; others 0 in 1) | 9930 9930 9930 (0.6 s; others 0 in 1) |  |
| `pipeline-own` | 8,649 | 8,650 | +1 | +0.012% | 8649 8649 8649 (0.6 s; others 0 in 1) | 8649 8650 8650 (0.6 s; others 0 in 1) |  |
| `get-browser-own` | 19,595 | 19,595 | 0 | 0.000% | 19595 19595 19595 (0.7 s; others 0 in 1) | 19595 19595 19595 (0.7 s; others 0 in 1) |  |
| `page-browser-own` | 205,785 | 205,847 | +62 | +0.030% | 205785 205784 205785 (0.9 s; others 0 in 1) | 205846 205847 205847 (0.9 s; others 0 in 1) |  |
| `unstaged-any-long-own` | 22,946 | 22,946 | 0 | 0.000% | 22945 22946 22946 (0.6 s; others 0 in 1) | 22946 22946 22946 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,417 | 31,417 | 0 | 0.000% | 31416 31417 31417 (3.7 s; others 1020 in 1) | 31417 31417 31417 (3.7 s; others 1020 in 1) |  |
| `post-chunked-own` | 20,133 | 20,133 | 0 | 0.000% | 20133 20133 20133 (0.5 s; others 0 in 1) | 20133 20133 20133 (0.5 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,934 | 46,934 | 0 | 0.000% | 46934 46934 46934 (0.8 s; others 0 in 1) | 46934 46934 46934 (0.8 s; others 0 in 1) |  |
| `close-own` | 23,128 | 21,846 | -1,282 | -5.543% | 23143 23128 23126 (2.1 s; others 128629 in 1; serving + others per window; warm/count watch frees: 23014562 + 128628; 240/1000, 22999639 + 128628; 240/1000, 22997302 + 128629; 240/1000) | 21837 21846 21859 (2.0 s; others 136411 in 1; serving + others per window; warm/count watch frees: 21700907 + 136411; 240/1000, 21710083 + 136400; 240/1000, 21722930 + 136410; 240/1000) |  |
| `switch-own` | 37,204 | 35,901 | -1,303 | -3.502% | 37227 37201 37204 (2.1 s; others 136458 in 1; serving + others per window; warm/count watch frees: 37090826 + 136458; 240/1000, 37064877 + 136448; 240/1000, 37068011 + 136448; 240/1000) | 35926 35886 35901 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 35789943 + 136449; 240/1000, 35749611 + 136449; 240/1000, 35764573 + 136449; 240/1000) |  |
| `get-10-own` | 15,107 | 15,107 | 0 | 0.000% | 15107 15107 15107 (0.6 s; others 0 in 1) | 15107 15107 15107 (0.7 s; others 0 in 1) |  |
| `options-star-own` | 15,068 | 15,068 | 0 | 0.000% | 15068 15068 15068 (0.5 s; others 0 in 1) | 15068 15068 15068 (0.5 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,504 | 19,201 | -1,303 | -6.355% | 20561 20504 20491 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20430639 + 130301; 240/1000, 20373681 + 130301; 240/1000, 20361073 + 130301; 240/1000) | 19201 19203 19189 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 19070880 + 130301; 240/1000, 19073006 + 130291; 240/1000, 19058222 + 130292; 240/1000) |  |
| `connect-portless-own` | 20,678 | 19,356 | -1,322 | -6.393% | 20695 20664 20678 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20564681 + 130290; 240/1000, 20533291 + 130301; 240/1000, 20548172 + 130291; 240/1000) | 19376 19351 19356 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 19246155 + 130290; 240/1000, 19220967 + 130301; 240/1000, 19225509 + 130301; 240/1000) |  |
| `empty-leading-lines-own` | 14,647 | 13,341 | -1,306 | -8.917% | 14647 14653 14637 (4.0 s; others 130789 in 1; serving + others per window; warm/count watch frees: 14516682 + 130738; 240/1000, 14522457 + 130679; 240/1000, 14506230 + 130789; 240/1000) | 13343 13341 13340 (4.1 s; others 130792 in 1; serving + others per window; warm/count watch frees: 13211833 + 130792; 240/1000, 13210694 + 130679; 240/1000, 13208943 + 130734; 240/1000) |  |
| `long-method-head-own` | 22,340 | 21,031 | -1,309 | -5.859% | 22340 22343 22331 (4.2 s; others 129676 in 1; serving + others per window; warm/count watch frees: 22212234 + 128198; 240/1000, 22213276 + 129676; 240/1000, 22203054 + 128254; 240/1000) | 21061 21031 21017 (4.1 s; others 129786 in 1; serving + others per window; warm/count watch frees: 20932871 + 128224; 240/1000, 20901561 + 129786; 240/1000, 20889172 + 128199; 240/1000) |  |
| `short-method-head-own` | 15,385 | 14,081 | -1,304 | -8.476% | 15397 15382 15385 (4.2 s; others 129786 in 1; serving + others per window; warm/count watch frees: 15267153 + 129786; 240/1000, 15253959 + 128145; 240/1000, 15254997 + 129731; 240/1000) | 14089 14081 14072 (4.1 s; others 129731 in 1; serving + others per window; warm/count watch frees: 13961000 + 128224; 240/1000, 13951181 + 129731; 240/1000, 13943735 + 128199; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,655 | 43,349 | -1,306 | -2.925% | 44655 44651 44657 (5.1 s; others 153189 in 1; serving + others per window; warm/count watch frees: 44501703 + 153056; 240/1000, 44497763 + 153189; 240/1000, 44503553 + 153098; 240/1000) | 43349 43343 43350 (5.1 s; others 153240 in 1; serving + others per window; warm/count watch frees: 43195726 + 153115; 240/1000, 43189907 + 153098; 240/1000, 43196377 + 153240; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,661 | 43,329 | -1,332 | -2.982% | 44677 44661 44647 (5.1 s; others 153259 in 1; serving + others per window; warm/count watch frees: 44523974 + 153259; 240/1000, 44507715 + 153079; 240/1000, 44493931 + 153240; 240/1000) | 43329 43329 43322 (5.2 s; others 153357 in 1; serving + others per window; warm/count watch frees: 43175622 + 153283; 240/1000, 43175482 + 153057; 240/1000, 43168456 + 153357; 240/1000) |  |
| `many-request-fields-own` | 32,451 | 31,135 | -1,316 | -4.055% | 32458 32439 32451 (4.1 s; others 137652 in 1; serving + others per window; warm/count watch frees: 32327344 + 130848; 240/1000, 32308034 + 130733; 240/1000, 32313382 + 137652; 240/1000) | 31151 31135 31130 (4.2 s; others 130792 in 1; serving + others per window; warm/count watch frees: 31020108 + 130792; 240/1000, 31004671 + 130788; 240/1000, 30999432 + 130733; 240/1000) |  |
| `json-compressed-own` | 102,121 | 102,122 | +1 | +0.001% | 102121 102121 102121 (0.8 s; others 0 in 1) | 102122 102122 102122 (0.8 s; others 0 in 1) |  |
| `get-handed-own` | 13,061 | 13,061 | 0 | 0.000% | 13061 13061 13061 (0.6 s; others 0 in 1) | 13061 13061 13061 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,310 | 17,308 | -2 | -0.012% | 17310 17310 17310 (0.6 s; others 0 in 1) | 17308 17308 17308 (0.7 s; others 0 in 1) |  |
| `reset-own` | 23,462 | 22,143 | -1,319 | -5.622% | 23494 23462 23401 (3.0 s; others 152962 in 1; serving + others per window; warm/count watch frees: 23341501 + 152962; 240/1000, 23310330 + 151522; 240/1000, 23248123 + 152958; 240/1000) | 22143 22154 22048 (3.1 s; others 152920 in 1; serving + others per window; warm/count watch frees: 21990867 + 152060; 240/1000, 22001238 + 152903; 240/1000, 21894960 + 152920; 240/1000) |  |
| `unsendable-head-own` | 16,644 | 15,334 | -1,310 | -7.871% | 16665 16643 16644 (1.9 s; others 130414 in 1; serving + others per window; warm/count watch frees: 16534997 + 130413; 240/1000, 16512800 + 130414; 240/1000, 16513582 + 130414; 240/1000) | 15354 15334 15334 (2.0 s; others 130423 in 1; serving + others per window; warm/count watch frees: 15223299 + 130412; 240/1000, 15203681 + 130423; 240/1000, 15203489 + 130210; 240/1000) |  |
| `quiet-timeout-own` | 29,425 | 28,114 | -1,311 | -4.455% | 29426 29425 29421 (7.1 s; others 307702 in 1; serving + others per window; warm/count watch frees: 29118233 + 307702; 240/1000, 29116965 + 307590; 240/1000, 29113361 + 307400; 240/1000) | 28114 28100 28123 (7.1 s; others 310033 in 1; serving + others per window; warm/count watch frees: 27804558 + 309838; 240/1000, 27791598 + 308234; 240/1000, 27812469 + 310033; 240/1000) |  |
| `quiet-timeout-10-own` | 26,157 | 24,854 | -1,303 | -4.981% | 26183 26157 26150 (7.0 s; others 307609 in 1; serving + others per window; warm/count watch frees: 25875508 + 307609; 240/1000, 25850013 + 307031; 240/1000, 25843297 + 306621; 240/1000) | 24866 24850 24854 (7.1 s; others 307898 in 1; serving + others per window; warm/count watch frees: 24558870 + 307273; 240/1000, 24542490 + 307898; 240/1000, 24546540 + 307220; 240/1000) |  |
| `idle-feed-own` | 33,902 | 32,594 | -1,308 | -3.858% | 33904 33902 33902 (3.8 s; others 136955 in 1; serving + others per window; warm/count watch frees: 33767040 + 136955; 240/1000, 33765747 + 135885; 240/1000, 33765651 + 136824; 240/1000) | 32610 32594 32592 (4.3 s; others 159666 in 1; serving + others per window; warm/count watch frees: 32450374 + 159666; 240/1000, 32456879 + 137068; 240/1000, 32455603 + 136860; 240/1000) |  |
| `half-close-reply-own` | 28,815 | 27,483 | -1,332 | -4.623% | 28826 28815 28768 (2.1 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28696060 + 130334; 240/1000, 28684968 + 130344; 240/1000, 28638118 + 130334; 240/1000) | 27506 27478 27483 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 27375347 + 130334; 240/1000, 27347961 + 130345; 240/1000, 27352257 + 130334; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,092 | 26,095 | +3 | +0.011% | 26092 26092 26093 (task only; thread totals for context; 9.3 s; others 388201 in 1; serving + others per window; warm/count watch frees: 38527303 + 387102; 240/1000, 38547243 + 388201; 240/1000, 38522993 + 387887; 240/1000) | 26095 26095 26094 (task only; thread totals for context; 9.4 s; others 390315 in 1; serving + others per window; warm/count watch frees: 37401491 + 390315; 240/1000, 37246855 + 389481; 240/1000, 37198078 + 389958; 240/1000) |  |
| `closing-drain-own` | 26,072 | 24,745 | -1,327 | -5.090% | 26072 26058 26093 (2.1 s; others 136411 in 1; serving + others per window; warm/count watch frees: 25943796 + 128618; 240/1000, 25921243 + 136409; 240/1000, 25956288 + 136411; 240/1000) | 24818 24745 24736 (2.0 s; others 136411 in 1; serving + others per window; warm/count watch frees: 24681529 + 136409; 240/1000, 24608731 + 136411; 240/1000, 24600022 + 136409; 240/1000) |  |
| `body-reset-own` | 42,942 | 41,632 | -1,310 | -3.051% | 42942 42942 42942 (5.4 s; others 126289 in 1; serving + others per window; warm/count watch frees: 42815964 + 126289; 240/1000, 42816020 + 126270; 240/1000, 42815638 + 126277; 240/1000) | 41633 41632 41632 (5.5 s; others 126355 in 1; serving + others per window; warm/count watch frees: 41506250 + 126355; 240/1000, 41505880 + 126255; 240/1000, 41505494 + 126251; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,170 | 123,856 | -1,314 | -1.050% | 125212 125170 125155 (2.4 s; others 152797 in 1; serving + others per window; warm/count watch frees: 125060667 + 150890; 240/1000, 125017485 + 152797; 240/1000, 125002217 + 152797; 240/1000) | 123900 123856 123839 (2.4 s; others 152752 in 1; serving + others per window; warm/count watch frees: 123747364 + 152563; 240/1000, 123704632 + 151040; 240/1000, 123685757 + 152752; 240/1000) |  |
| `text-planned` | 8,808 | 8,807 | -1 | -0.011% | 8808 8808 8807 (0.6 s; others 0 in 1) | 8807 8807 8807 (0.6 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,468 | 9,468 | 0 | 0.000% | 9468 9468 9468 (0.5 s; others 0 in 1) | 9468 9468 9468 (0.6 s; others 0 in 1) |  |
| `words-deadline` | 10,506 | 10,505 | -1 | -0.010% | 10506 10506 10506 (0.7 s; others 0 in 1) | 10506 10505 10505 (0.6 s; others 0 in 1) |  |
| `words-compression` | 9,603 | 9,603 | 0 | 0.000% | 9603 9603 9603 (0.7 s; others 0 in 1) | 9603 9603 9603 (0.7 s; others 0 in 1) |  |
| `words-origins` | 8,807 | 8,807 | 0 | 0.000% | 8807 8807 8807 (0.7 s; others 0 in 1) | 8807 8807 8807 (0.6 s; others 0 in 1) |  |
| `words-error-pages` | 13,881 | 13,881 | 0 | 0.000% | 13881 13881 13881 (0.6 s; others 0 in 1) | 13881 13881 13881 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,218 | 6,218 | 0 | 0.000% | 6218 6218 6218 (0.5 s; others 0 in 1) | 6218 6218 6215 (0.6 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,631 | 10,630 | -1 | -0.009% | 10631 10631 10630 (0.6 s; others 0 in 1) | 10630 10630 10628 (0.6 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,500 | 7,500 | 0 | 0.000% | 7501 7499 7500 (0.7 s; others 0 in 1) | 7500 7500 7500 (0.6 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,707 | 11,706 | -1 | -0.009% | 11707 11707 11707 (0.6 s; others 0 in 1) | 11706 11703 11706 (0.6 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,218 | 6,218 | 0 | 0.000% | 6218 6218 6218 (0.7 s; others 0 in 1) | 6218 6216 6218 (0.7 s; others 0 in 1) |  |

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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,137,792) | 30,698,400 (31,145,984) 30,698,400 (31,137,792) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,201,024) 34,698,400 (35,196,928) | 34,698,400 (35,196,928) 34,698,400 (35,205,120) 34,698,400 (35,201,024) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,347,168 (8,818,688) 21,343,072 (8,818,688) | 21,347,168 (8,818,688) 21,347,168 (8,818,688) 21,347,168 (8,818,688) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,145,984) 30,698,400 (31,141,888) 30,698,400 (31,137,792) | 30,698,400 (31,137,792) 30,698,400 (31,137,792) 30,698,400 (31,141,888) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,196,928) 34,698,400 (35,196,928) | 34,698,400 (35,196,928) 34,698,400 (35,192,832) 34,698,400 (35,196,928) |  |
| before any byte, own_http1 on | 21,347,168 | 21,343,072 | -4,096 | -0.02% | 16,384 | 21,343,072 (8,818,688) 21,347,168 (8,802,304) 21,347,168 (8,818,688) | 21,343,072 (8,814,592) 21,347,168 (8,822,784) 21,343,072 (8,818,688) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10399744 before, 41537536 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10264576 before, 41406464 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10559488 before, 41697280 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10506240 before, 41652224 after, 31145984 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10596352 before, 41734144 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10256384 before, 41394176 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10489856 before, 45686784 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10436608 before, 45637632 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10375168 before, 45572096 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10555392 before, 45752320 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7041 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10690560 before, 45895680 after, 35205120 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10485760 before, 45686784 after, 35201024 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10530816 before, 19353600 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10227712 before, 19046400 after, 8818688 grown, in 4096-byte pages)
base, before any byte, run 3: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10448896 before, 19267584 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10526720 before, 19345408 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10440704 before, 19259392 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10358784 before, 19177472 after, 8818688 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10424320 before, 41570304 after, 31145984 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10145792 before, 41287680 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10182656 before, 41320448 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10510336 before, 41648128 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10178560 before, 41316352 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10571776 before, 41713664 after, 31141888 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10399744 before, 45596672 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10526720 before, 45723648 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10240000 before, 45436928 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10563584 before, 45760512 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10477568 before, 45670400 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10563584 before, 45760512 after, 35196928 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10670080 before, 19488768 after, 8818688 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10469376 before, 19271680 after, 8802304 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10723328 before, 19542016 after, 8818688 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21343072 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10653696 before, 19468288 after, 8814592 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10567680 before, 19390464 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10522624 before, 19341312 after, 8818688 grown, in 4096-byte pages)
```
