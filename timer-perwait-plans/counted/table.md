## What a request costs: `7e8571735` against `2f2f139a9`

**Does not pass as counted:** `connect-tunnel` runs 317 more instructions a request than base's 20,502, over the budget of 102 (+0.5%). Read from the description: `Request path: counted`, at line 1. By CONTRIBUTING.md (Pull requests, item 2.1) the change is then measured: the description says `Request path: measured`, gives what the measured way asks, and keeps these counts.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,061 | 13,061 | 0 | 0.000% | 13061 13061 13061 (0.5 s; others 0 in 1) | 13061 13061 13061 (0.6 s; others 0 in 1) |  |
| `post` | 10,966 | 10,967 | +1 | +0.009% | 10966 10966 10967 (0.5 s; others 0 in 1) | 10967 10967 10967 (0.7 s; others 0 in 1) |  |
| `post-absolute` | 13,778 | 13,778 | 0 | 0.000% | 13779 13778 13778 (0.6 s; others 0 in 1) | 13778 13778 13778 (0.5 s; others 0 in 1) |  |
| `unstaged` | 9,930 | 9,930 | 0 | 0.000% | 9930 9930 9930 (0.7 s; others 0 in 1) | 9930 9930 9930 (0.7 s; others 0 in 1) |  |
| `pipeline` | 8,649 | 8,649 | 0 | 0.000% | 8649 8649 8649 (0.7 s; others 0 in 1) | 8649 8649 8649 (0.7 s; others 0 in 1) |  |
| `text` | 14,137 | 14,137 | 0 | 0.000% | 14137 14137 14137 (0.7 s; others 0 in 1) | 14137 14137 14137 (0.7 s; others 0 in 1) |  |
| `page` | 27,339 | 27,338 | -1 | -0.004% | 27339 27339 27339 (0.8 s; others 0 in 1) | 27338 27338 27338 (0.8 s; others 0 in 1) |  |
| `page-prose` | 19,514 | 19,513 | -1 | -0.005% | 19514 19514 19514 (0.7 s; others 0 in 1) | 19513 19513 19513 (0.7 s; others 0 in 1) |  |
| `page-public` | 32,021 | 32,020 | -1 | -0.003% | 32020 32021 32021 (0.8 s; others 0 in 1) | 32020 32020 32021 (0.8 s; others 0 in 1) |  |
| `prefill-f32` | 19,210 | 19,209 | -1 | -0.005% | 19210 19210 19210 (0.6 s; others 0 in 1) | 19210 19209 19209 (0.6 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,250 | 19,249 | -1 | -0.005% | 19250 19250 19250 (0.6 s; others 0 in 1) | 19249 19249 19249 (0.6 s; others 0 in 1) |  |
| `prefill-f64` | 20,073 | 20,072 | -1 | -0.005% | 20073 20073 20073 (0.7 s; others 0 in 1) | 20072 20072 20072 (0.7 s; others 0 in 1) |  |
| `get-browser` | 19,594 | 19,594 | 0 | 0.000% | 19594 19594 19594 (0.6 s; others 0 in 1) | 19594 19594 19594 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,202 | 22,202 | 0 | 0.000% | 22202 22202 22202 (0.6 s; others 0 in 1) | 22202 22202 22202 (0.6 s; others 0 in 1) |  |
| `page-browser` | 205,863 | 205,846 | -17 | -0.008% | 205863 205863 205864 (0.8 s; others 0 in 1) | 205846 205845 205846 (0.9 s; others 0 in 1) |  |
| `get-any` | 12,978 | 12,977 | -1 | -0.008% | 12978 12977 12978 (0.6 s; others 0 in 1) | 12977 12977 12977 (0.6 s; others 0 in 1) |  |
| `unstaged-any` | 9,846 | 9,846 | 0 | 0.000% | 9846 9846 9846 (0.6 s; others 0 in 1) | 9846 9846 9846 (0.6 s; others 0 in 1) |  |
| `get-any-last` | 19,767 | 19,767 | 0 | 0.000% | 19767 19767 19767 (0.7 s; others 0 in 1) | 19767 19767 19767 (0.5 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,398 | 15,398 | 0 | 0.000% | 15398 15398 15398 (0.6 s; others 0 in 1) | 15398 15398 15397 (0.6 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,991 | 9,991 | 0 | 0.000% | 9991 9991 9991 (0.7 s; others 0 in 1) | 9991 9991 9991 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,945 | 22,946 | +1 | +0.004% | 22945 22945 22945 (0.7 s; others 0 in 1) | 22946 22946 22946 (0.7 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,090 | 23,090 | 0 | 0.000% | 23090 23089 23090 (0.7 s; others 0 in 1) | 23090 23090 23090 (0.6 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,854 | 9,854 | 0 | 0.000% | 9854 9854 9854 (0.7 s; others 0 in 1) | 9854 9854 9854 (0.5 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,993 | 9,994 | +1 | +0.010% | 9993 9993 9993 (0.6 s; others 0 in 1) | 9993 9994 9994 (0.7 s; others 0 in 1) |  |
| `unstaged-fields` | 12,035 | 12,035 | 0 | 0.000% | 12035 12035 12035 (0.6 s; others 0 in 1) | 12035 12035 12035 (0.6 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,306 | 9,306 | 0 | 0.000% | 9306 9306 9306 (0.7 s; others 0 in 1) | 9306 9306 9306 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,026 | 8,026 | 0 | 0.000% | 8026 8026 8026 (0.7 s; others 0 in 1) | 8026 8026 8026 (0.6 s; others 0 in 1) |  |
| `media` | 14,030 | 14,030 | 0 | 0.000% | 14030 14030 14030 (0.6 s; others 0 in 1) | 14030 14030 14030 (0.6 s; others 0 in 1) |  |
| `media-stream` | 16,353 | 16,353 | 0 | 0.000% | 16353 16353 16353 (0.7 s; others 0 in 1) | 16353 16353 16353 (0.6 s; others 0 in 1) |  |
| `json` | 14,394 | 14,394 | 0 | 0.000% | 14394 14394 14394 (0.7 s; others 0 in 1) | 14394 14394 14393 (0.5 s; others 0 in 1) |  |
| `json-prose` | 20,673 | 20,673 | 0 | 0.000% | 20673 20673 20673 (0.7 s; others 0 in 1) | 20673 20673 20673 (0.7 s; others 0 in 1) |  |
| `json-read-host` | 8,379 | 8,379 | 0 | 0.000% | 8379 8379 8379 (0.7 s; others 0 in 1) | 8379 8379 8379 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,874 | 9,873 | -1 | -0.010% | 9874 9874 9873 (0.7 s; others 0 in 1) | 9873 9873 9873 (0.6 s; others 0 in 1) |  |
| `json-read-nginx` | 11,043 | 11,043 | 0 | 0.000% | 11043 11043 11043 (0.7 s; others 0 in 1) | 11043 11043 11043 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 13,251 | 13,251 | 0 | 0.000% | 13251 13251 13251 (0.6 s; others 0 in 1) | 13251 13251 13252 (0.6 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,231 | 14,231 | 0 | 0.000% | 14230 14231 14231 (0.6 s; others 0 in 1) | 14231 14231 14231 (0.6 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,588 | 18,589 | +1 | +0.005% | 18588 18588 18589 (0.6 s; others 0 in 1) | 18589 18589 18589 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 16,268 | 16,268 | 0 | 0.000% | 16269 16268 16268 (0.7 s; others 0 in 1) | 16268 16268 16268 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 16,317 | 16,316 | -1 | -0.006% | 16316 16317 16317 (0.7 s; others 0 in 1) | 16317 16316 16316 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 15,845 | 15,845 | 0 | 0.000% | 15844 15845 15845 (0.7 s; others 0 in 1) | 15845 15845 15845 (0.7 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 16,898 | 16,899 | +1 | +0.006% | 16898 16898 16899 (0.7 s; others 0 in 1) | 16899 16899 16899 (0.6 s; others 0 in 1) |  |
| `json-read-api-key` | 14,553 | 14,553 | 0 | 0.000% | 14553 14553 14553 (0.7 s; others 0 in 1) | 14553 14553 14553 (0.6 s; others 0 in 1) |  |
| `json-read-wide` | 20,637 | 20,638 | +1 | +0.005% | 20637 20637 20637 (0.7 s; others 0 in 1) | 20637 20638 20638 (0.7 s; others 0 in 1) |  |
| `json-write` | 10,904 | 10,904 | 0 | 0.000% | 10904 10904 10904 (0.6 s; others 0 in 1) | 10904 10904 10904 (0.7 s; others 0 in 1) |  |
| `json-write-origin` | 13,461 | 13,461 | 0 | 0.000% | 13461 13461 13460 (0.9 s; others 0 in 1) | 13461 13461 13460 (0.8 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,009 | 19,009 | 0 | 0.000% | 19009 19009 19008 (0.9 s; others 0 in 1) | 19009 19009 19009 (0.7 s; others 0 in 1) |  |
| `json-write-cookie` | 11,565 | 11,565 | 0 | 0.000% | 11565 11565 11565 (0.7 s; others 0 in 1) | 11565 11565 11565 (0.7 s; others 0 in 1) |  |
| `json-write-api-key` | 17,517 | 17,517 | 0 | 0.000% | 17517 17517 17517 (0.7 s; others 0 in 1) | 17516 17517 17517 (0.7 s; others 0 in 1) |  |
| `json-write-browser` | 25,109 | 25,109 | 0 | 0.000% | 25110 25109 25109 (0.7 s; others 0 in 1) | 25109 25109 25109 (0.6 s; others 0 in 1) |  |
| `json-value` | 417,583 | 417,596 | +13 | +0.003% | 417583 417582 417583 (1.6 s; others 236 in 1) | 417596 417596 417596 (1.8 s; others 236 in 1) |  |
| `post-fields` | 17,294 | 17,294 | 0 | 0.000% | 17294 17294 17294 (0.7 s; others 0 in 1) | 17294 17294 17294 (0.7 s; others 0 in 1) |  |
| `post-api-key` | 17,550 | 17,550 | 0 | 0.000% | 17550 17550 17550 (0.6 s; others 0 in 1) | 17550 17550 17550 (0.6 s; others 0 in 1) |  |
| `post-coding` | 17,149 | 17,148 | -1 | -0.006% | 17149 17149 17149 (0.6 s; others 0 in 1) | 17148 17148 17149 (0.7 s; others 0 in 1) |  |
| `cookie-path` | 18,032 | 18,032 | 0 | 0.000% | 18033 18032 18032 (0.8 s; others 0 in 1) | 18032 18032 18032 (0.7 s; others 0 in 1) |  |
| `redirect-target` | 19,977 | 19,977 | 0 | 0.000% | 19977 19977 19977 (0.6 s; others 0 in 1) | 19977 19977 19977 (0.6 s; others 0 in 1) |  |
| `rebuilt-json` | 15,074 | 15,074 | 0 | 0.000% | 15074 15074 15074 (0.7 s; others 0 in 1) | 15074 15074 15074 (0.7 s; others 0 in 1) |  |
| `static-get` | 19,842 | 19,839 | -3 | -0.015% | 19842 19842 19842 (0.6 s; others 0 in 1) | 19839 19839 19840 (0.5 s; others 0 in 1) |  |
| `static-range` | 21,108 | 21,108 | 0 | 0.000% | 21108 21108 21108 (0.6 s; others 0 in 1) | 21108 21108 21108 (0.6 s; others 0 in 1) |  |
| `static-match-range` | 22,522 | 22,519 | -3 | -0.013% | 22522 22522 22522 (0.6 s; others 0 in 1) | 22519 22518 22519 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,546 | 22,543 | -3 | -0.013% | 22547 22546 22544 (0.7 s; others 0 in 1) | 22543 22543 22543 (0.6 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,701 | 22,698 | -3 | -0.013% | 22701 22701 22701 (0.7 s; others 0 in 1) | 22697 22698 22698 (0.7 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,264 | 23,260 | -4 | -0.017% | 23264 23264 23264 (0.6 s; others 0 in 1) | 23260 23260 23260 (0.7 s; others 0 in 1) |  |
| `static-304-identity` | 18,423 | 18,422 | -1 | -0.005% | 18423 18423 18423 (0.6 s; others 0 in 1) | 18422 18422 18422 (0.6 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,036 | 19,036 | 0 | 0.000% | 19036 19036 19036 (0.6 s; others 0 in 1) | 19036 19036 19036 (0.6 s; others 0 in 1) |  |
| `static-304-zstd` | 20,199 | 20,198 | -1 | -0.005% | 20199 20199 20199 (0.7 s; others 0 in 1) | 20198 20198 20198 (0.7 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,208 | 22,206 | -2 | -0.009% | 22208 22208 22208 (0.8 s; others 0 in 1) | 22205 22206 22206 (0.7 s; others 0 in 1) |  |
| `screen-json` | 18,725 | 18,725 | 0 | 0.000% | 18725 18725 18725 (0.7 s; others 0 in 1) | 18726 18725 18725 (0.7 s; others 0 in 1) |  |
| `post-chunked` | 20,133 | 20,131 | -2 | -0.010% | 20133 20133 20133 (0.7 s; others 0 in 1) | 20131 20131 20131 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,934 | 46,932 | -2 | -0.004% | 46934 46934 46934 (0.7 s; others 0 in 1) | 46932 46932 46932 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,106 | 15,106 | 0 | 0.000% | 15106 15106 15106 (0.7 s; others 0 in 1) | 15106 15106 15106 (0.7 s; others 0 in 1) |  |
| `options-star` | 15,068 | 15,068 | 0 | 0.000% | 15068 15068 15068 (0.7 s; others 0 in 1) | 15068 15068 15068 (0.7 s; others 0 in 1) |  |
| `connect-tunnel` | 20,502 | 20,819 | +317 | +1.546% | 20524 20499 20502 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20394132 + 130291; 240/1000, 20368224 + 130301; 240/1000, 20371417 + 130301; 240/1000) | 21224 20819 20527 (2.3 s; others 134909 in 1; serving + others per window; warm/count watch frees: 21088751 + 134833; 240/1000, 20684272 + 134909; 240/1000, 20396392 + 130301; 240/1000) | over the budget |
| `connect-portless` | 20,675 | 20,674 | -1 | -0.005% | 20701 20675 20667 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20570331 + 130301; 240/1000, 20544219 + 130291; 240/1000, 20536359 + 130291; 240/1000) | 20702 20674 20662 (1.8 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20571800 + 130291; 240/1000, 20543547 + 130291; 240/1000, 20531561 + 130291; 240/1000) |  |
| `empty-leading-lines` | 14,657 | 14,640 | -17 | -0.116% | 14661 14657 14639 (4.0 s; others 130792 in 1; serving + others per window; warm/count watch frees: 14530282 + 130737; 240/1000, 14526511 + 130792; 240/1000, 14508248 + 130680; 240/1000) | 14657 14640 14639 (4.0 s; others 130793 in 1; serving + others per window; warm/count watch frees: 14525840 + 130793; 240/1000, 14509332 + 130679; 240/1000, 14508414 + 130734; 240/1000) |  |
| `long-method-head` | 22,341 | 22,333 | -8 | -0.036% | 22341 22342 22330 (3.9 s; others 128199 in 1; serving + others per window; warm/count watch frees: 22212391 + 128169; 240/1000, 22214257 + 128199; 240/1000, 22201971 + 128144; 240/1000) | 22360 22333 22331 (4.2 s; others 129731 in 1; serving + others per window; warm/count watch frees: 22231953 + 128114; 240/1000, 22203083 + 129731; 240/1000, 22202655 + 128199; 240/1000) |  |
| `short-method-head` | 15,391 | 15,400 | +9 | +0.058% | 15405 15391 15390 (4.2 s; others 129731 in 1; serving + others per window; warm/count watch frees: 15277221 + 128224; 240/1000, 15261724 + 129731; 240/1000, 15260180 + 129731; 240/1000) | 15400 15402 15377 (4.1 s; others 128255 in 1; serving + others per window; warm/count watch frees: 15271957 + 128199; 240/1000, 15274153 + 128255; 240/1000, 15248965 + 128199; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,635 | 44,639 | +4 | +0.009% | 44667 44628 44635 (5.2 s; others 153298 in 1; serving + others per window; warm/count watch frees: 44513350 + 153298; 240/1000, 44475253 + 153189; 240/1000, 44482146 + 153099; 240/1000) | 44639 44627 44650 (5.0 s; others 153170 in 1; serving + others per window; warm/count watch frees: 44486350 + 153112; 240/1000, 44473971 + 153170; 240/1000, 44497037 + 153129; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,642 | 44,638 | -4 | -0.009% | 44642 44648 44617 (5.0 s; others 153149 in 1; serving + others per window; warm/count watch frees: 44488363 + 153149; 240/1000, 44494935 + 153075; 240/1000, 44463794 + 153079; 240/1000) | 44653 44638 44625 (5.0 s; others 153208 in 1; serving + others per window; warm/count watch frees: 44499770 + 153111; 240/1000, 44484672 + 153134; 240/1000, 44471567 + 153208; 240/1000) |  |
| `many-request-fields` | 32,454 | 32,451 | -3 | -0.009% | 32454 32461 32445 (4.0 s; others 130789 in 1; serving + others per window; warm/count watch frees: 32323060 + 130737; 240/1000, 32330211 + 130789; 240/1000, 32314649 + 130734; 240/1000) | 32460 32451 32443 (4.0 s; others 130789 in 1; serving + others per window; warm/count watch frees: 32328861 + 130683; 240/1000, 32320497 + 130678; 240/1000, 32312536 + 130789; 240/1000) |  |
| `unstaged-any-long-split` | 31,417 | 31,416 | -1 | -0.003% | 31419 31417 31417 (4.7 s; others 1020 in 1) | 31416 31416 31416 (3.6 s; others 1020 in 1) |  |
| `close` | 23,143 | 23,123 | -20 | -0.086% | 23143 23144 23123 (1.9 s; others 136400 in 1; serving + others per window; warm/count watch frees: 23014581 + 128618; 240/1000, 23007449 + 136400; 240/1000, 22994093 + 128619; 240/1000) | 23141 23123 23121 (1.9 s; others 130336 in 1; serving + others per window; warm/count watch frees: 23010455 + 130335; 240/1000, 22993111 + 130335; 240/1000, 22990828 + 130336; 240/1000) |  |
| `switch` | 37,205 | 37,197 | -8 | -0.022% | 37229 37205 37198 (2.0 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37092470 + 136449; 240/1000, 37068637 + 136449; 240/1000, 37061655 + 136449; 240/1000) | 37222 37197 37195 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37085300 + 136449; 240/1000, 37060789 + 136449; 240/1000, 37058492 + 136449; 240/1000) |  |
| `get-log` | 15,202 | 15,202 | 0 | 0.000% | 15202 15202 15202 (0.6 s; others 0 in 1) | 15202 15202 15202 (0.8 s; others 0 in 1) |  |
| `get-own` | 13,061 | 13,061 | 0 | 0.000% | 13061 13061 13061 (0.6 s; others 0 in 1) | 13061 13061 13061 (0.7 s; others 0 in 1) |  |
| `post-own` | 10,967 | 10,967 | 0 | 0.000% | 10966 10967 10967 (0.7 s; others 0 in 1) | 10967 10967 10967 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,931 | 9,930 | -1 | -0.010% | 9931 9931 9931 (0.7 s; others 0 in 1) | 9930 9930 9930 (0.7 s; others 0 in 1) |  |
| `pipeline-own` | 8,649 | 8,649 | 0 | 0.000% | 8649 8649 8650 (0.7 s; others 0 in 1) | 8649 8649 8649 (0.7 s; others 0 in 1) |  |
| `get-browser-own` | 19,594 | 19,594 | 0 | 0.000% | 19594 19594 19594 (0.6 s; others 0 in 1) | 19594 19594 19594 (0.7 s; others 0 in 1) |  |
| `page-browser-own` | 205,864 | 205,846 | -18 | -0.009% | 205863 205864 205864 (0.9 s; others 0 in 1) | 205845 205846 205846 (0.8 s; others 0 in 1) |  |
| `unstaged-any-long-own` | 22,946 | 22,946 | 0 | 0.000% | 22946 22946 22946 (0.7 s; others 0 in 1) | 22946 22946 22946 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,417 | 31,417 | 0 | 0.000% | 31417 31417 31417 (3.8 s; others 1020 in 1) | 31417 31417 31417 (3.7 s; others 1020 in 1) |  |
| `post-chunked-own` | 20,133 | 20,132 | -1 | -0.005% | 20133 20133 20134 (0.6 s; others 0 in 1) | 20132 20132 20132 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,934 | 46,932 | -2 | -0.004% | 46935 46934 46934 (0.9 s; others 0 in 1) | 46932 46932 46932 (0.8 s; others 0 in 1) |  |
| `close-own` | 23,133 | 23,126 | -7 | -0.030% | 23146 23133 23126 (1.9 s; others 136400 in 1; serving + others per window; warm/count watch frees: 23017476 + 128618; 240/1000, 22996535 + 136400; 240/1000, 22997243 + 128619; 240/1000) | 23133 23126 23123 (1.9 s; others 130336 in 1; serving + others per window; warm/count watch frees: 23002658 + 130335; 240/1000, 22995442 + 130336; 240/1000, 22993156 + 130334; 240/1000) |  |
| `switch-own` | 37,198 | 37,206 | +8 | +0.022% | 37218 37197 37198 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37081323 + 136449; 240/1000, 37060804 + 136449; 240/1000, 37061656 + 136449; 240/1000) | 37225 37198 37206 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37088406 + 136449; 240/1000, 37061654 + 136449; 240/1000, 37069413 + 136449; 240/1000) |  |
| `get-10-own` | 15,106 | 15,107 | +1 | +0.007% | 15106 15106 15107 (0.7 s; others 0 in 1) | 15107 15107 15107 (0.7 s; others 0 in 1) |  |
| `options-star-own` | 15,068 | 15,068 | 0 | 0.000% | 15068 15068 15068 (0.6 s; others 0 in 1) | 15068 15068 15068 (0.7 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,502 | 20,501 | -1 | -0.005% | 20516 20502 20499 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20385510 + 130291; 240/1000, 20372075 + 130301; 240/1000, 20368226 + 130292; 240/1000) | 20509 20498 20501 (1.8 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20378415 + 130291; 240/1000, 20367378 + 130291; 240/1000, 20370322 + 130292; 240/1000) |  |
| `connect-portless-own` | 20,668 | 20,681 | +13 | +0.063% | 20686 20668 20666 (1.8 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20555388 + 130291; 240/1000, 20537893 + 130291; 240/1000, 20535530 + 130292; 240/1000) | 20686 20681 20670 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20556034 + 130291; 240/1000, 20550473 + 130291; 240/1000, 20540192 + 130291; 240/1000) |  |
| `empty-leading-lines-own` | 14,639 | 14,654 | +15 | +0.102% | 14662 14639 14637 (4.0 s; others 130790 in 1; serving + others per window; warm/count watch frees: 14531189 + 130738; 240/1000, 14507985 + 130734; 240/1000, 14506615 + 130790; 240/1000) | 14660 14654 14642 (4.0 s; others 130735 in 1; serving + others per window; warm/count watch frees: 14528984 + 130734; 240/1000, 14523575 + 130734; 240/1000, 14511655 + 130735; 240/1000) |  |
| `long-method-head-own` | 22,339 | 22,338 | -1 | -0.004% | 22336 22340 22339 (4.0 s; others 128254 in 1; serving + others per window; warm/count watch frees: 22207995 + 128224; 240/1000, 22211387 + 128254; 240/1000, 22210718 + 128144; 240/1000) | 22345 22338 22337 (4.0 s; others 128255 in 1; serving + others per window; warm/count watch frees: 22216633 + 128255; 240/1000, 22209556 + 128254; 240/1000, 22209066 + 128254; 240/1000) |  |
| `short-method-head-own` | 15,391 | 15,393 | +2 | +0.013% | 15410 15391 15387 (4.1 s; others 129979 in 1; serving + others per window; warm/count watch frees: 15281781 + 128169; 240/1000, 15260522 + 129979; 240/1000, 15258903 + 128199; 240/1000) | 15393 15398 15387 (4.1 s; others 128199 in 1; serving + others per window; warm/count watch frees: 15264842 + 128114; 240/1000, 15269367 + 128199; 240/1000, 15259112 + 128144; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,653 | 44,633 | -20 | -0.045% | 44669 44653 44634 (5.2 s; others 153351 in 1; serving + others per window; warm/count watch frees: 44515613 + 153351; 240/1000, 44499584 + 153296; 240/1000, 44480724 + 153204; 240/1000) | 44678 44631 44633 (5.1 s; others 153276 in 1; serving + others per window; warm/count watch frees: 44524659 + 153276; 240/1000, 44478179 + 153239; 240/1000, 44479778 + 153189; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,620 | 44,641 | +21 | +0.047% | 44620 44617 44630 (5.1 s; others 153330 in 1; serving + others per window; warm/count watch frees: 44466562 + 153330; 240/1000, 44464152 + 153165; 240/1000, 44476551 + 153170; 240/1000) | 44641 44625 44641 (5.0 s; others 153134 in 1; serving + others per window; warm/count watch frees: 44488224 + 153134; 240/1000, 44471448 + 153094; 240/1000, 44488309 + 153134; 240/1000) |  |
| `many-request-fields-own` | 32,454 | 32,454 | 0 | 0.000% | 32455 32453 32454 (4.2 s; others 137596 in 1; serving + others per window; warm/count watch frees: 32324555 + 130789; 240/1000, 32322143 + 130734; 240/1000, 32316599 + 137596; 240/1000) | 32455 32454 32453 (4.3 s; others 135834 in 1; serving + others per window; warm/count watch frees: 32324761 + 130738; 240/1000, 32318259 + 135834; 240/1000, 32322599 + 130679; 240/1000) |  |
| `json-compressed-own` | 102,121 | 102,122 | +1 | +0.001% | 102122 102121 102121 (0.9 s; others 0 in 1) | 102122 102122 102122 (0.9 s; others 0 in 1) |  |
| `get-handed-own` | 13,061 | 13,061 | 0 | 0.000% | 13061 13061 13061 (0.7 s; others 0 in 1) | 13061 13061 13061 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,310 | 17,309 | -1 | -0.006% | 17310 17310 17310 (0.7 s; others 0 in 1) | 17309 17309 17309 (0.8 s; others 0 in 1) |  |
| `reset-own` | 23,483 | 23,491 | +8 | +0.034% | 23497 23454 23483 (3.0 s; others 152964 in 1; serving + others per window; warm/count watch frees: 23344489 + 152917; 240/1000, 23302203 + 151524; 240/1000, 23330187 + 152964; 240/1000) | 23492 23491 23452 (2.9 s; others 152964 in 1; serving + others per window; warm/count watch frees: 23339991 + 152112; 240/1000, 23337962 + 152964; 240/1000, 23299296 + 152964; 240/1000) |  |
| `unsendable-head-own` | 16,667 | 16,646 | -21 | -0.126% | 16669 16657 16667 (1.9 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16538761 + 130413; 240/1000, 16526306 + 130210; 240/1000, 16536395 + 130412; 240/1000) | 16657 16646 16646 (1.9 s; others 130423 in 1; serving + others per window; warm/count watch frees: 16526302 + 130413; 240/1000, 16515942 + 130210; 240/1000, 16515996 + 130423; 240/1000) |  |
| `quiet-timeout-own` | 29,422 | 29,413 | -9 | -0.031% | 29439 29422 29413 (7.3 s; others 310687 in 1; serving + others per window; warm/count watch frees: 29128313 + 310687; 240/1000, 29114739 + 307537; 240/1000, 29106264 + 306879; 240/1000) | 29431 29413 29408 (7.2 s; others 308193 in 1; serving + others per window; warm/count watch frees: 29124053 + 307347; 240/1000, 29104887 + 308193; 240/1000, 29099898 + 307878; 240/1000) |  |
| `quiet-timeout-10-own` | 26,172 | 26,169 | -3 | -0.011% | 26188 26172 26162 (7.4 s; others 314022 in 1; serving + others per window; warm/count watch frees: 25874403 + 314022; 240/1000, 25860612 + 311391; 240/1000, 25851765 + 309985; 240/1000) | 26175 26160 26169 (7.3 s; others 313574 in 1; serving + others per window; warm/count watch frees: 25865714 + 308960; 240/1000, 25846377 + 313574; 240/1000, 25857251 + 311837; 240/1000) |  |
| `idle-feed-own` | 33,904 | 33,903 | -1 | -0.003% | 33904 33904 33903 (3.5 s; others 137068 in 1; serving + others per window; warm/count watch frees: 33769175 + 135239; 240/1000, 33766793 + 137010; 240/1000, 33765965 + 137068; 240/1000) | 33903 33903 33902 (3.6 s; others 137068 in 1; serving + others per window; warm/count watch frees: 33765877 + 136737; 240/1000, 33765745 + 137068; 240/1000, 33766369 + 135841; 240/1000) |  |
| `half-close-reply-own` | 28,833 | 28,838 | +5 | +0.017% | 28854 28651 28833 (2.1 s; others 130335 in 1; serving + others per window; warm/count watch frees: 28724034 + 130334; 240/1000, 28520746 + 130335; 240/1000, 28703084 + 130335; 240/1000) | 28859 28837 28838 (2.0 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28728753 + 130344; 240/1000, 28706701 + 130335; 240/1000, 28707684 + 130335; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,093 | 26,093 | 0 | 0.000% | 26093 26093 26093 (task only; thread totals for context; 9.6 s; others 393105 in 1; serving + others per window; warm/count watch frees: 38547275 + 387324; 240/1000, 38671341 + 389583; 240/1000, 38721064 + 393105; 240/1000) | 26093 26093 26092 (task only; thread totals for context; 9.4 s; others 391467 in 1; serving + others per window; warm/count watch frees: 38678322 + 388161; 240/1000, 38599401 + 391467; 240/1000, 38582887 + 390425; 240/1000) |  |
| `closing-drain-own` | 26,112 | 26,099 | -13 | -0.050% | 26183 26050 26112 (2.1 s; others 136411 in 1; serving + others per window; warm/count watch frees: 26054026 + 128627; 240/1000, 25913753 + 136411; 240/1000, 25975469 + 136409; 240/1000) | 26099 26170 26033 (2.0 s; others 130344 in 1; serving + others per window; warm/count watch frees: 25968925 + 130344; 240/1000, 26040043 + 130334; 240/1000, 25902661 + 130334; 240/1000) |  |
| `body-reset-own` | 42,942 | 42,945 | +3 | +0.007% | 42942 42942 42942 (5.3 s; others 126369 in 1; serving + others per window; warm/count watch frees: 42815713 + 126369; 240/1000, 42815894 + 126251; 240/1000, 42816057 + 126312; 240/1000) | 42945 42946 42945 (5.4 s; others 127193 in 1; serving + others per window; warm/count watch frees: 42817837 + 127193; 240/1000, 42818369 + 127157; 240/1000, 42818084 + 127176; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,166 | 125,172 | +6 | +0.005% | 125214 125166 125162 (2.5 s; others 152795 in 1; serving + others per window; warm/count watch frees: 125062745 + 150890; 240/1000, 125014267 + 151874; 240/1000, 125009484 + 152795; 240/1000) | 125219 125172 125160 (2.3 s; others 157684 in 1; serving + others per window; warm/count watch frees: 125066269 + 152752; 240/1000, 125014363 + 157684; 240/1000, 125002391 + 157684; 240/1000) |  |
| `text-planned` | 8,807 | 8,808 | +1 | +0.011% | 8807 8808 8807 (0.7 s; others 0 in 1) | 8808 8808 8808 (0.7 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,468 | 9,468 | 0 | 0.000% | 9468 9468 9468 (0.7 s; others 0 in 1) | 9468 9468 9468 (0.6 s; others 0 in 1) |  |
| `words-deadline` | 10,506 | 10,505 | -1 | -0.010% | 10506 10506 10506 (0.7 s; others 0 in 1) | 10506 10505 10505 (0.5 s; others 0 in 1) |  |
| `words-compression` | 9,603 | 9,603 | 0 | 0.000% | 9603 9603 9603 (0.7 s; others 0 in 1) | 9603 9603 9603 (0.7 s; others 0 in 1) |  |
| `words-origins` | 8,807 | 8,807 | 0 | 0.000% | 8807 8807 8808 (0.7 s; others 0 in 1) | 8808 8807 8807 (0.5 s; others 0 in 1) |  |
| `words-error-pages` | 13,881 | 13,881 | 0 | 0.000% | 13881 13881 13881 (0.6 s; others 0 in 1) | 13881 13881 13881 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,218 | 6,218 | 0 | 0.000% | 6218 6218 6218 (0.6 s; others 0 in 1) | 6218 6218 6218 (0.6 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,631 | 10,631 | 0 | 0.000% | 10631 10631 10631 (0.6 s; others 0 in 1) | 10631 10631 10631 (0.7 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,501 | 7,500 | -1 | -0.013% | 7501 7501 7500 (0.7 s; others 0 in 1) | 7501 7500 7500 (0.6 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,707 | 11,707 | 0 | 0.000% | 11707 11707 11707 (0.6 s; others 0 in 1) | 11707 11707 11706 (0.6 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,218 | 6,218 | 0 | 0.000% | 6218 6218 6218 (0.6 s; others 0 in 1) | 6218 6218 6218 (0.6 s; others 0 in 1) |  |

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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,145,984) | 30,698,400 (31,141,888) 30,698,400 (30,879,744) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,328,000) 34,698,400 (35,192,832) | 34,698,400 (35,192,832) 34,698,400 (35,196,928) 34,698,400 (35,196,928) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,826,880) 21,347,168 (8,822,784) 21,347,168 (8,806,400) | 21,347,168 (8,826,880) 21,347,168 (8,818,688) 21,347,168 (8,826,880) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,141,888) 30,698,400 (31,137,792) 30,698,400 (31,141,888) | 30,698,400 (31,145,984) 30,698,400 (31,137,792) 30,698,400 (31,137,792) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,201,024) 34,698,400 (35,196,928) 34,698,400 (35,196,928) | 34,698,400 (35,201,024) 34,698,400 (35,192,832) 34,698,400 (35,192,832) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,347,168 (8,822,784) 21,343,072 (8,810,496) | 21,347,168 (8,822,784) 21,347,168 (8,826,880) 21,347,168 (8,826,880) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9744384 before, 40882176 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9895936 before, 41037824 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9830400 before, 40976384 after, 31145984 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9691136 before, 40833024 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6176 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9609216 before, 40488960 after, 30879744 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9801728 before, 40939520 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9916416 before, 45113344 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7066 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9592832 before, 44920832 after, 35328000 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9752576 before, 44945408 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9904128 before, 45096960 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9871360 before, 45068288 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9527296 before, 44724224 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9596928 before, 18423808 after, 8826880 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9621504 before, 18444288 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1761 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9707520 before, 18513920 after, 8806400 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9641984 before, 18468864 after, 8826880 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9859072 before, 18677760 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9719808 before, 18546688 after, 8826880 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9834496 before, 40976384 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9707520 before, 40845312 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9691136 before, 40833024 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9814016 before, 40960000 after, 31145984 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9928704 before, 41066496 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9674752 before, 40812544 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9916416 before, 45117440 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9814016 before, 45010944 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9818112 before, 45015040 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9674752 before, 44875776 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9760768 before, 44953600 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10018816 before, 45211648 after, 35192832 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9752576 before, 18575360 after, 8822784 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9826304 before, 18649088 after, 8822784 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21343072 live bytes; resident 1762 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9535488 before, 18345984 after, 8810496 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9773056 before, 18595840 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9650176 before, 18477056 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9895936 before, 18722816 after, 8826880 grown, in 4096-byte pages)
```
