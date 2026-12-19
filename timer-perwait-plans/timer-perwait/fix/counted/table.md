## What a request costs: `2087b2a39` against `e3904a657`

**Passes as counted.** No case's instruction count rises by more than +0.5% of base's, no case's allocations rise, idle memory does not rise, and both builds gave every case its answer. Read from the description: `Request path: counted`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,082 | 13,082 | 0 | 0.000% | 13082 13082 13082 (0.5 s; others 0 in 1) | 13082 13082 13082 (0.7 s; others 0 in 1) |  |
| `post` | 10,358 | 10,358 | 0 | 0.000% | 10358 10358 10358 (0.7 s; others 0 in 1) | 10358 10358 10358 (0.7 s; others 0 in 1) |  |
| `post-absolute` | 13,160 | 13,160 | 0 | 0.000% | 13160 13160 13160 (0.7 s; others 0 in 1) | 13160 13160 13161 (0.6 s; others 0 in 1) |  |
| `unstaged` | 9,953 | 9,952 | -1 | -0.010% | 9953 9953 9953 (0.7 s; others 0 in 1) | 9953 9952 9952 (0.7 s; others 0 in 1) |  |
| `pipeline` | 8,671 | 8,671 | 0 | 0.000% | 8671 8671 8671 (0.6 s; others 0 in 1) | 8671 8671 8671 (0.6 s; others 0 in 1) |  |
| `text` | 14,153 | 14,153 | 0 | 0.000% | 14153 14153 14153 (0.6 s; others 0 in 1) | 14153 14153 14153 (0.6 s; others 0 in 1) |  |
| `page` | 27,354 | 27,354 | 0 | 0.000% | 27354 27354 27354 (0.6 s; others 0 in 1) | 27354 27354 27354 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,529 | 19,529 | 0 | 0.000% | 19529 19529 19529 (0.6 s; others 0 in 1) | 19529 19529 19529 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,036 | 32,036 | 0 | 0.000% | 32036 32036 32036 (0.6 s; others 0 in 1) | 32036 32036 32036 (0.7 s; others 0 in 1) |  |
| `prefill-f32` | 19,231 | 19,231 | 0 | 0.000% | 19231 19230 19231 (0.7 s; others 0 in 1) | 19231 19231 19232 (0.7 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,276 | 19,276 | 0 | 0.000% | 19276 19276 19276 (0.7 s; others 0 in 1) | 19276 19276 19276 (0.7 s; others 0 in 1) |  |
| `prefill-f64` | 20,093 | 20,094 | +1 | +0.005% | 20093 20093 20094 (0.7 s; others 0 in 1) | 20094 20094 20094 (0.7 s; others 0 in 1) |  |
| `get-browser` | 19,616 | 19,617 | +1 | +0.005% | 19616 19616 19616 (0.7 s; others 0 in 1) | 19616 19617 19617 (0.7 s; others 0 in 1) |  |
| `text-browser` | 22,219 | 22,219 | 0 | 0.000% | 22219 22219 22219 (0.6 s; others 0 in 1) | 22219 22219 22219 (0.7 s; others 0 in 1) |  |
| `page-browser` | 205,861 | 205,803 | -58 | -0.028% | 205861 205861 205862 (1.0 s; others 255 in 1) | 205802 205803 205803 (1.0 s; others 255 in 1) |  |
| `get-any` | 13,000 | 13,000 | 0 | 0.000% | 13000 13000 13000 (0.6 s; others 0 in 1) | 13001 13000 13000 (0.7 s; others 0 in 1) |  |
| `unstaged-any` | 9,870 | 9,871 | +1 | +0.010% | 9870 9870 9871 (0.7 s; others 0 in 1) | 9871 9871 9871 (0.7 s; others 0 in 1) |  |
| `get-any-last` | 19,795 | 19,795 | 0 | 0.000% | 19796 19795 19795 (0.7 s; others 0 in 1) | 19795 19795 19795 (0.6 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,424 | 15,424 | 0 | 0.000% | 15424 15424 15424 (0.7 s; others 0 in 1) | 15424 15424 15424 (0.6 s; others 0 in 1) |  |
| `unstaged-any-name` | 10,015 | 10,015 | 0 | 0.000% | 10015 10015 10015 (0.7 s; others 0 in 1) | 10015 10015 10016 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,969 | 22,970 | +1 | +0.004% | 22969 22969 22969 (0.7 s; others 0 in 1) | 22969 22970 22970 (0.6 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,114 | 23,114 | 0 | 0.000% | 23114 23114 23114 (0.7 s; others 0 in 1) | 23113 23114 23114 (0.6 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,878 | 9,878 | 0 | 0.000% | 9878 9878 9878 (0.7 s; others 0 in 1) | 9878 9878 9878 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 10,016 | 10,016 | 0 | 0.000% | 10016 10016 10016 (0.7 s; others 0 in 1) | 10015 10016 10016 (0.7 s; others 0 in 1) |  |
| `unstaged-fields` | 12,061 | 12,061 | 0 | 0.000% | 12061 12061 12061 (0.6 s; others 0 in 1) | 12061 12061 12061 (0.7 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,328 | 9,328 | 0 | 0.000% | 9328 9328 9328 (0.7 s; others 0 in 1) | 9328 9328 9329 (0.7 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,048 | 8,048 | 0 | 0.000% | 8049 8048 8048 (0.7 s; others 0 in 1) | 8048 8048 8048 (0.6 s; others 0 in 1) |  |
| `media` | 14,046 | 14,046 | 0 | 0.000% | 14046 14046 14046 (0.6 s; others 0 in 1) | 14046 14046 14046 (0.7 s; others 0 in 1) |  |
| `media-stream` | 16,374 | 16,374 | 0 | 0.000% | 16374 16374 16374 (0.7 s; others 0 in 1) | 16374 16374 16374 (0.6 s; others 0 in 1) |  |
| `json` | 14,409 | 14,409 | 0 | 0.000% | 14409 14409 14410 (0.6 s; others 0 in 1) | 14410 14409 14409 (0.7 s; others 0 in 1) |  |
| `json-prose` | 20,689 | 20,689 | 0 | 0.000% | 20689 20689 20689 (0.6 s; others 0 in 1) | 20689 20689 20689 (0.7 s; others 0 in 1) |  |
| `json-read-host` | 8,273 | 8,273 | 0 | 0.000% | 8273 8273 8273 (0.7 s; others 0 in 1) | 8273 8273 8273 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,118 | 9,118 | 0 | 0.000% | 9118 9119 9118 (0.7 s; others 0 in 1) | 9118 9118 9119 (0.6 s; others 0 in 1) |  |
| `json-read-nginx` | 9,865 | 9,865 | 0 | 0.000% | 9865 9865 9865 (0.7 s; others 0 in 1) | 9865 9865 9864 (0.5 s; others 0 in 1) |  |
| `json-read-node` | 11,109 | 11,109 | 0 | 0.000% | 11109 11109 11109 (0.7 s; others 0 in 1) | 11109 11109 11109 (0.7 s; others 0 in 1) |  |
| `json-read-node-auth` | 11,680 | 11,679 | -1 | -0.009% | 11680 11680 11680 (0.6 s; others 0 in 1) | 11679 11679 11679 (0.7 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,635 | 18,635 | 0 | 0.000% | 18634 18635 18635 (0.7 s; others 0 in 1) | 18635 18635 18635 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 12,728 | 12,727 | -1 | -0.008% | 12728 12728 12727 (0.7 s; others 0 in 1) | 12727 12727 12727 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 12,769 | 12,770 | +1 | +0.008% | 12769 12769 12769 (0.7 s; others 0 in 1) | 12769 12770 12770 (0.7 s; others 0 in 1) |  |
| `json-read-identity` | 12,490 | 12,490 | 0 | 0.000% | 12490 12490 12490 (0.7 s; others 0 in 1) | 12490 12490 12490 (0.6 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 13,090 | 13,090 | 0 | 0.000% | 13090 13090 13090 (0.6 s; others 0 in 1) | 13090 13090 13090 (0.7 s; others 0 in 1) |  |
| `json-read-api-key` | 14,578 | 14,578 | 0 | 0.000% | 14578 14578 14578 (0.6 s; others 0 in 1) | 14578 14578 14578 (0.6 s; others 0 in 1) |  |
| `json-read-wide` | 15,524 | 15,524 | 0 | 0.000% | 15524 15524 15524 (0.6 s; others 0 in 1) | 15524 15524 15524 (0.6 s; others 0 in 1) |  |
| `json-write` | 10,693 | 10,693 | 0 | 0.000% | 10693 10693 10693 (0.6 s; others 0 in 1) | 10693 10693 10693 (0.6 s; others 0 in 1) |  |
| `json-write-origin` | 13,108 | 13,108 | 0 | 0.000% | 13108 13108 13108 (0.7 s; others 0 in 1) | 13108 13108 13108 (0.6 s; others 0 in 1) |  |
| `json-write-cross-site` | 18,304 | 18,304 | 0 | 0.000% | 18304 18304 18304 (0.7 s; others 0 in 1) | 18304 18304 18304 (0.7 s; others 0 in 1) |  |
| `json-write-cookie` | 11,033 | 11,034 | +1 | +0.009% | 11033 11033 11034 (0.7 s; others 0 in 1) | 11034 11034 11034 (0.7 s; others 0 in 1) |  |
| `json-write-api-key` | 17,541 | 17,541 | 0 | 0.000% | 17541 17541 17541 (0.6 s; others 0 in 1) | 17541 17541 17540 (0.6 s; others 0 in 1) |  |
| `json-write-browser` | 25,129 | 25,130 | +1 | +0.004% | 25130 25129 25129 (0.7 s; others 0 in 1) | 25130 25130 25130 (0.6 s; others 0 in 1) |  |
| `json-value` | 417,332 | 417,326 | -6 | -0.001% | 417333 417332 417332 (1.7 s; others 236 in 1) | 417327 417326 417326 (1.8 s; others 236 in 1) |  |
| `post-fields` | 17,319 | 17,319 | 0 | 0.000% | 17319 17319 17319 (0.6 s; others 0 in 1) | 17319 17319 17319 (0.7 s; others 0 in 1) |  |
| `post-api-key` | 17,567 | 17,567 | 0 | 0.000% | 17567 17567 17567 (0.5 s; others 0 in 1) | 17567 17567 17567 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,168 | 17,169 | +1 | +0.006% | 17168 17168 17168 (0.7 s; others 0 in 1) | 17169 17169 17168 (0.7 s; others 0 in 1) |  |
| `cookie-path` | 18,053 | 18,053 | 0 | 0.000% | 18053 18053 18053 (0.7 s; others 0 in 1) | 18053 18053 18053 (0.6 s; others 0 in 1) |  |
| `redirect-target` | 19,993 | 19,993 | 0 | 0.000% | 19993 19993 19993 (0.5 s; others 0 in 1) | 19993 19993 19993 (0.6 s; others 0 in 1) |  |
| `rebuilt-json` | 15,091 | 15,090 | -1 | -0.007% | 15091 15091 15091 (0.6 s; others 0 in 1) | 15091 15090 15090 (0.7 s; others 0 in 1) |  |
| `static-get` | 19,850 | 19,853 | +3 | +0.015% | 19850 19850 19850 (0.6 s; others 0 in 1) | 19853 19853 19853 (0.6 s; others 0 in 1) |  |
| `static-range` | 21,115 | 21,116 | +1 | +0.005% | 21115 21115 21115 (0.7 s; others 0 in 1) | 21116 21116 21116 (0.7 s; others 0 in 1) |  |
| `static-match-range` | 22,524 | 22,527 | +3 | +0.013% | 22524 22524 22524 (0.6 s; others 0 in 1) | 22527 22527 22527 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,548 | 22,551 | +3 | +0.013% | 22548 22548 22548 (0.6 s; others 0 in 1) | 22551 22551 22548 (0.7 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,702 | 22,706 | +4 | +0.018% | 22702 22702 22702 (0.7 s; others 0 in 1) | 22706 22706 22706 (0.6 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,265 | 23,268 | +3 | +0.013% | 23265 23265 23265 (0.6 s; others 0 in 1) | 23268 23268 23268 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 18,429 | 18,430 | +1 | +0.005% | 18429 18429 18429 (0.6 s; others 0 in 1) | 18430 18430 18430 (0.7 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,043 | 19,044 | +1 | +0.005% | 19043 19043 19043 (0.7 s; others 0 in 1) | 19044 19044 19044 (0.7 s; others 0 in 1) |  |
| `static-304-zstd` | 20,212 | 20,212 | 0 | 0.000% | 20212 20211 20212 (0.7 s; others 0 in 1) | 20215 20212 20212 (0.7 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,217 | 22,220 | +3 | +0.014% | 22217 22217 22216 (0.7 s; others 0 in 1) | 22220 22220 22220 (0.7 s; others 0 in 1) |  |
| `screen-json` | 18,738 | 18,738 | 0 | 0.000% | 18738 18738 18738 (0.7 s; others 0 in 1) | 18738 18738 18738 (0.7 s; others 0 in 1) |  |
| `post-chunked` | 19,295 | 19,298 | +3 | +0.016% | 19295 19295 19295 (0.7 s; others 0 in 1) | 19297 19298 19298 (0.8 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,103 | 46,105 | +2 | +0.004% | 46103 46103 46103 (0.8 s; others 0 in 1) | 46105 46105 46105 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,139 | 15,139 | 0 | 0.000% | 15139 15139 15139 (0.6 s; others 0 in 1) | 15139 15139 15139 (0.7 s; others 0 in 1) |  |
| `options-star` | 15,083 | 15,083 | 0 | 0.000% | 15083 15083 15083 (0.6 s; others 0 in 1) | 15083 15083 15083 (0.6 s; others 0 in 1) |  |
| `connect-tunnel` | 20,433 | 20,436 | +3 | +0.015% | 20445 20433 20425 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20314659 + 130301; 240/1000, 20302842 + 130301; 240/1000, 20294858 + 130290; 240/1000) | 20443 20431 20436 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20312354 + 130291; 240/1000, 20300366 + 130291; 240/1000, 20306002 + 130290; 240/1000) |  |
| `connect-portless` | 20,585 | 20,595 | +10 | +0.049% | 20608 20582 20585 (1.8 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20477958 + 130291; 240/1000, 20452053 + 130291; 240/1000, 20454986 + 130291; 240/1000) | 20601 20595 20585 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20471032 + 130291; 240/1000, 20464546 + 130291; 240/1000, 20454314 + 130292; 240/1000) |  |
| `empty-leading-lines` | 14,657 | 14,657 | 0 | 0.000% | 14676 14657 14657 (4.1 s; others 130737 in 1; serving + others per window; warm/count watch frees: 14545301 + 130737; 240/1000, 14526168 + 130734; 240/1000, 14525831 + 130735; 240/1000) | 14674 14657 14650 (4.0 s; others 130792 in 1; serving + others per window; warm/count watch frees: 14543171 + 130792; 240/1000, 14526641 + 130752; 240/1000, 14518839 + 130735; 240/1000) |  |
| `long-method-head` | 22,347 | 22,347 | 0 | 0.000% | 22362 22346 22347 (4.0 s; others 128170 in 1; serving + others per window; warm/count watch frees: 22233862 + 128114; 240/1000, 22217859 + 128144; 240/1000, 22219102 + 128170; 240/1000) | 22369 22347 22346 (4.1 s; others 129676 in 1; serving + others per window; warm/count watch frees: 22240749 + 128224; 240/1000, 22219205 + 128198; 240/1000, 22215979 + 129676; 240/1000) |  |
| `short-method-head` | 15,407 | 15,404 | -3 | -0.019% | 15411 15407 15397 (4.0 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15282711 + 128253; 240/1000, 15278613 + 128144; 240/1000, 15268813 + 128254; 240/1000) | 15425 15403 15404 (4.0 s; others 129731 in 1; serving + others per window; warm/count watch frees: 15296658 + 128114; 240/1000, 15275079 + 128253; 240/1000, 15274734 + 129731; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,720 | 44,707 | -13 | -0.029% | 44740 44705 44720 (4.9 s; others 153134 in 1; serving + others per window; warm/count watch frees: 44586883 + 153075; 240/1000, 44551511 + 153079; 240/1000, 44566404 + 153134; 240/1000) | 44706 44712 44707 (4.9 s; others 153189 in 1; serving + others per window; warm/count watch frees: 44552803 + 153039; 240/1000, 44559177 + 153098; 240/1000, 44554188 + 153189; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,700 | 44,708 | +8 | +0.018% | 44727 44700 44697 (5.0 s; others 153130 in 1; serving + others per window; warm/count watch frees: 44574318 + 153094; 240/1000, 44546982 + 153091; 240/1000, 44543714 + 153130; 240/1000) | 44719 44707 44708 (5.0 s; others 153151 in 1; serving + others per window; warm/count watch frees: 44565719 + 153131; 240/1000, 44553573 + 153091; 240/1000, 44554383 + 153151; 240/1000) |  |
| `many-request-fields` | 32,475 | 32,461 | -14 | -0.043% | 32496 32475 32456 (4.3 s; others 137855 in 1; serving + others per window; warm/count watch frees: 32358005 + 137855; 240/1000, 32344561 + 130733; 240/1000, 32325505 + 130734; 240/1000) | 32460 32461 32468 (4.0 s; others 130788 in 1; serving + others per window; warm/count watch frees: 32329665 + 130737; 240/1000, 32329905 + 130788; 240/1000, 32337363 + 130734; 240/1000) |  |
| `unstaged-any-long-split` | 31,457 | 31,457 | 0 | 0.000% | 31457 31457 31457 (3.8 s; others 1020 in 1) | 31457 31457 31457 (3.8 s; others 1020 in 1) |  |
| `close` | 23,037 | 23,043 | +6 | +0.026% | 23048 23037 23034 (1.9 s; others 130336 in 1; serving + others per window; warm/count watch frees: 22917776 + 130335; 240/1000, 22906451 + 130336; 240/1000, 22904125 + 130336; 240/1000) | 23065 23043 23031 (1.9 s; others 128628 in 1; serving + others per window; warm/count watch frees: 22936705 + 128628; 240/1000, 22914338 + 128619; 240/1000, 22901909 + 128619; 240/1000) |  |
| `switch` | 37,160 | 37,156 | -4 | -0.011% | 37194 37160 37156 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37057958 + 136449; 240/1000, 37023105 + 136449; 240/1000, 37019938 + 136449; 240/1000) | 37179 37156 37155 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37042990 + 136448; 240/1000, 37019139 + 136449; 240/1000, 37018556 + 136448; 240/1000) |  |
| `get-log` | 15,218 | 15,218 | 0 | 0.000% | 15219 15218 15218 (0.6 s; others 0 in 1) | 15218 15218 15218 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,082 | 13,082 | 0 | 0.000% | 13082 13082 13082 (0.6 s; others 0 in 1) | 13082 13082 13082 (0.7 s; others 0 in 1) |  |
| `post-own` | 10,358 | 10,358 | 0 | 0.000% | 10358 10358 10358 (0.6 s; others 0 in 1) | 10358 10358 10358 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,952 | 9,952 | 0 | 0.000% | 9952 9952 9952 (0.7 s; others 0 in 1) | 9952 9952 9953 (0.6 s; others 0 in 1) |  |
| `pipeline-own` | 8,671 | 8,671 | 0 | 0.000% | 8672 8671 8671 (0.6 s; others 0 in 1) | 8671 8671 8671 (0.7 s; others 0 in 1) |  |
| `get-browser-own` | 19,616 | 19,616 | 0 | 0.000% | 19616 19616 19616 (0.7 s; others 0 in 1) | 19616 19616 19616 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 205,861 | 205,803 | -58 | -0.028% | 205862 205861 205861 (0.9 s; others 0 in 1) | 205803 205802 205803 (1.0 s; others 255 in 1) |  |
| `unstaged-any-long-own` | 22,969 | 22,969 | 0 | 0.000% | 22970 22969 22969 (0.6 s; others 0 in 1) | 22969 22969 22969 (0.5 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,457 | 31,457 | 0 | 0.000% | 31457 31458 31456 (4.4 s; others 1020 in 1) | 31457 31456 31457 (3.8 s; others 1020 in 1) |  |
| `post-chunked-own` | 19,295 | 19,298 | +3 | +0.016% | 19295 19295 19296 (0.6 s; others 0 in 1) | 19297 19298 19298 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,103 | 46,105 | +2 | +0.004% | 46103 46103 46103 (0.7 s; others 0 in 1) | 46105 46105 46105 (0.7 s; others 0 in 1) |  |
| `close-own` | 23,032 | 23,039 | +7 | +0.030% | 23047 23032 23029 (1.9 s; others 130345 in 1; serving + others per window; warm/count watch frees: 22916822 + 130345; 240/1000, 22901849 + 130335; 240/1000, 22898659 + 130336; 240/1000) | 23055 23039 23039 (1.9 s; others 128629 in 1; serving + others per window; warm/count watch frees: 22926393 + 128618; 240/1000, 22910555 + 128619; 240/1000, 22910522 + 128629; 240/1000) |  |
| `switch-own` | 37,160 | 37,164 | +4 | +0.011% | 37171 37160 37158 (2.0 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37034340 + 136449; 240/1000, 37023956 + 136449; 240/1000, 37021648 + 136449; 240/1000) | 37185 37157 37164 (2.0 s; others 136458 in 1; serving + others per window; warm/count watch frees: 37048465 + 136458; 240/1000, 37020802 + 136449; 240/1000, 37027108 + 136449; 240/1000) |  |
| `get-10-own` | 15,139 | 15,139 | 0 | 0.000% | 15139 15139 15139 (0.7 s; others 0 in 1) | 15139 15139 15139 (0.7 s; others 0 in 1) |  |
| `options-star-own` | 15,083 | 15,083 | 0 | 0.000% | 15083 15083 15083 (0.7 s; others 0 in 1) | 15083 15083 15083 (0.6 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,436 | 20,431 | -5 | -0.024% | 20436 20443 20425 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20306028 + 130291; 240/1000, 20312966 + 130291; 240/1000, 20294874 + 130292; 240/1000) | 20440 20421 20431 (1.8 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20310055 + 130291; 240/1000, 20291052 + 130291; 240/1000, 20300518 + 130292; 240/1000) |  |
| `connect-portless-own` | 20,582 | 20,595 | +13 | +0.063% | 20600 20579 20582 (1.8 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20469352 + 130291; 240/1000, 20448883 + 130291; 240/1000, 20452026 + 130292; 240/1000) | 20608 20595 20582 (1.8 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20477352 + 130291; 240/1000, 20464411 + 130291; 240/1000, 20452035 + 130291; 240/1000) |  |
| `empty-leading-lines-own` | 14,664 | 14,658 | -6 | -0.041% | 14664 14652 14664 (4.0 s; others 137543 in 1; serving + others per window; warm/count watch frees: 14533564 + 130789; 240/1000, 14521764 + 130734; 240/1000, 14526888 + 137543; 240/1000) | 14668 14651 14658 (4.0 s; others 130734 in 1; serving + others per window; warm/count watch frees: 14537608 + 130734; 240/1000, 14520694 + 130734; 240/1000, 14527754 + 130679; 240/1000) |  |
| `long-method-head-own` | 22,351 | 22,362 | +11 | +0.049% | 22364 22351 22347 (4.2 s; others 129731 in 1; serving + others per window; warm/count watch frees: 22235595 + 128169; 240/1000, 22221693 + 129731; 240/1000, 22217116 + 129731; 240/1000) | 22362 22349 22365 (4.3 s; others 128254 in 1; serving + others per window; warm/count watch frees: 22234286 + 128199; 240/1000, 22220310 + 128254; 240/1000, 22236738 + 128150; 240/1000) |  |
| `short-method-head-own` | 15,405 | 15,410 | +5 | +0.032% | 15420 15395 15405 (4.1 s; others 129731 in 1; serving + others per window; warm/count watch frees: 15292306 + 128061; 240/1000, 15265718 + 129676; 240/1000, 15274856 + 129731; 240/1000) | 15419 15410 15397 (4.2 s; others 129775 in 1; serving + others per window; warm/count watch frees: 15290949 + 128199; 240/1000, 15280044 + 129731; 240/1000, 15267716 + 129775; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,735 | 44,705 | -30 | -0.067% | 44748 44735 44720 (5.2 s; others 153315 in 1; serving + others per window; warm/count watch frees: 44594509 + 153315; 240/1000, 44581499 + 153239; 240/1000, 44566825 + 153295; 240/1000) | 44743 44705 44678 (5.1 s; others 153295 in 1; serving + others per window; warm/count watch frees: 44589498 + 153110; 240/1000, 44551696 + 153295; 240/1000, 44525375 + 153092; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,702 | 44,712 | +10 | +0.022% | 44717 44702 44696 (5.0 s; others 153113 in 1; serving + others per window; warm/count watch frees: 44564367 + 153113; 240/1000, 44548682 + 153113; 240/1000, 44542637 + 153110; 240/1000) | 44715 44712 44696 (4.9 s; others 153153 in 1; serving + others per window; warm/count watch frees: 44561866 + 153003; 240/1000, 44558802 + 153079; 240/1000, 44542378 + 153153; 240/1000) |  |
| `many-request-fields-own` | 32,477 | 32,464 | -13 | -0.040% | 32477 32477 32475 (4.1 s; others 130791 in 1; serving + others per window; warm/count watch frees: 32346102 + 130791; 240/1000, 32345989 + 130789; 240/1000, 32344024 + 130679; 240/1000) | 32477 32464 32464 (4.0 s; others 130792 in 1; serving + others per window; warm/count watch frees: 32346644 + 130792; 240/1000, 32333118 + 130734; 240/1000, 32333432 + 130734; 240/1000) |  |
| `json-compressed-own` | 101,640 | 101,639 | -1 | -0.001% | 101640 101640 101640 (0.7 s; others 0 in 1) | 101640 101639 101639 (0.8 s; others 0 in 1) |  |
| `get-handed-own` | 13,082 | 13,082 | 0 | 0.000% | 13082 13082 13082 (0.6 s; others 0 in 1) | 13082 13082 13082 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,337 | 17,337 | 0 | 0.000% | 17337 17338 17337 (0.7 s; others 0 in 1) | 17337 17337 17337 (0.7 s; others 0 in 1) |  |
| `reset-own` | 23,512 | 23,507 | -5 | -0.021% | 23518 23512 23459 (3.0 s; others 152112 in 1; serving + others per window; warm/count watch frees: 23365781 + 152112; 240/1000, 23360726 + 151579; 240/1000, 23307112 + 151560; 240/1000) | 23507 23520 23465 (3.0 s; others 152112 in 1; serving + others per window; warm/count watch frees: 23355185 + 152112; 240/1000, 23368411 + 151662; 240/1000, 23313299 + 151524; 240/1000) |  |
| `unsendable-head-own` | 16,683 | 16,671 | -12 | -0.072% | 16683 16674 16684 (1.9 s; others 130423 in 1; serving + others per window; warm/count watch frees: 16552604 + 130413; 240/1000, 16543993 + 130423; 240/1000, 16553469 + 130210; 240/1000) | 16681 16669 16671 (1.8 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16550290 + 130413; 240/1000, 16538300 + 130210; 240/1000, 16540801 + 130210; 240/1000) |  |
| `quiet-timeout-own` | 29,446 | 29,444 | -2 | -0.007% | 29458 29432 29446 (7.0 s; others 306031 in 1; serving + others per window; warm/count watch frees: 29151931 + 306009; 240/1000, 29126064 + 306031; 240/1000, 29140566 + 305819; 240/1000) | 29467 29444 29434 (7.0 s; others 306903 in 1; serving + others per window; warm/count watch frees: 29160216 + 306903; 240/1000, 29137864 + 306151; 240/1000, 29128165 + 306282; 240/1000) |  |
| `quiet-timeout-10-own` | 26,202 | 26,211 | +9 | +0.034% | 26213 26202 26199 (7.0 s; others 307254 in 1; serving + others per window; warm/count watch frees: 25905796 + 307254; 240/1000, 25895638 + 306697; 240/1000, 25892545 + 306355; 240/1000) | 26225 26199 26211 (7.0 s; others 306887 in 1; serving + others per window; warm/count watch frees: 25918438 + 306887; 240/1000, 25893742 + 305289; 240/1000, 25904390 + 306290; 240/1000) |  |
| `idle-feed-own` | 33,932 | 33,932 | 0 | 0.000% | 33932 33932 33931 (3.5 s; others 136959 in 1; serving + others per window; warm/count watch frees: 33795172 + 136792; 240/1000, 33795274 + 136959; 240/1000, 33794938 + 136084; 240/1000) | 33932 33932 33933 (3.6 s; others 137013 in 1; serving + others per window; warm/count watch frees: 33794881 + 136773; 240/1000, 33794812 + 136883; 240/1000, 33796067 + 137013; 240/1000) |  |
| `half-close-reply-own` | 28,842 | 28,840 | -2 | -0.007% | 28862 28842 28842 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 28731323 + 130334; 240/1000, 28711487 + 130345; 240/1000, 28711862 + 130335; 240/1000) | 28864 28840 28840 (1.9 s; others 130335 in 1; serving + others per window; warm/count watch frees: 28733296 + 130334; 240/1000, 28709951 + 130335; 240/1000, 28709383 + 130335; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,118 | 26,117 | -1 | -0.004% | 26117 26118 26118 (task only; thread totals for context; 9.2 s; others 387686 in 1; serving + others per window; warm/count watch frees: 38579569 + 386746; 240/1000, 38548926 + 387427; 240/1000, 38532027 + 387686; 240/1000) | 26117 26117 26118 (task only; thread totals for context; 9.6 s; others 394484 in 1; serving + others per window; warm/count watch frees: 38587399 + 386610; 240/1000, 38556078 + 385854; 240/1000, 38652023 + 394484; 240/1000) |  |
| `closing-drain-own` | 26,077 | 25,868 | -209 | -0.801% | 26046 26087 26077 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 25916041 + 130345; 240/1000, 25956822 + 130345; 240/1000, 25947065 + 130345; 240/1000) | 26170 25868 25812 (2.0 s; others 136411 in 1; serving + others per window; warm/count watch frees: 26041755 + 128629; 240/1000, 25731570 + 136409; 240/1000, 25675982 + 136411; 240/1000) |  |
| `body-reset-own` | 42,968 | 42,968 | 0 | 0.000% | 42968 42968 42968 (5.1 s; others 126367 in 1; serving + others per window; warm/count watch frees: 42841705 + 126348; 240/1000, 42841481 + 126350; 240/1000, 42841898 + 126367; 240/1000) | 42971 42968 42968 (5.3 s; others 127121 in 1; serving + others per window; warm/count watch frees: 42844247 + 127121; 240/1000, 42841745 + 126196; 240/1000, 42842013 + 126350; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,498 | 125,501 | +3 | +0.002% | 125542 125498 125478 (2.2 s; others 152809 in 1; serving + others per window; warm/count watch frees: 125389407 + 152797; 240/1000, 125345006 + 152797; 240/1000, 125324956 + 152809; 240/1000) | 125547 125501 125483 (2.2 s; others 157684 in 1; serving + others per window; warm/count watch frees: 125393960 + 152795; 240/1000, 125343625 + 157684; 240/1000, 125330358 + 152809; 240/1000) |  |
| `text-planned` | 8,699 | 8,699 | 0 | 0.000% | 8699 8699 8699 (0.7 s; others 0 in 1) | 8699 8699 8700 (0.6 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,033 | 9,033 | 0 | 0.000% | 9033 9033 9033 (0.6 s; others 0 in 1) | 9033 9033 9033 (0.7 s; others 0 in 1) |  |
| `words-deadline` | 10,397 | 10,397 | 0 | 0.000% | 10397 10397 10397 (0.6 s; others 0 in 1) | 10397 10397 10397 (0.7 s; others 0 in 1) |  |
| `words-compression` | 9,119 | 9,119 | 0 | 0.000% | 9119 9119 9119 (0.6 s; others 0 in 1) | 9119 9119 9119 (0.6 s; others 0 in 1) |  |
| `words-origins` | 8,700 | 8,700 | 0 | 0.000% | 8699 8700 8700 (0.6 s; others 0 in 1) | 8700 8700 8699 (0.7 s; others 0 in 1) |  |
| `words-error-pages` | 13,897 | 13,897 | 0 | 0.000% | 13897 13897 13897 (0.7 s; others 0 in 1) | 13897 13897 13897 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,238 | 6,238 | 0 | 0.000% | 6238 6238 6238 (0.6 s; others 0 in 1) | 6236 6238 6238 (0.5 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,651 | 10,651 | 0 | 0.000% | 10651 10651 10651 (0.7 s; others 0 in 1) | 10651 10651 10650 (0.7 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,521 | 7,520 | -1 | -0.013% | 7521 7521 7520 (0.7 s; others 0 in 1) | 7517 7520 7520 (0.7 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,720 | 11,721 | +1 | +0.009% | 11720 11720 11720 (0.7 s; others 0 in 1) | 11721 11721 11721 (0.7 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,238 | 6,238 | 0 | 0.000% | 6238 6238 6238 (0.6 s; others 0 in 1) | 6238 6238 6238 (0.6 s; others 0 in 1) |  |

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
| `json-read-wide` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,141,888) | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,201,024) 34,698,400 (35,196,928) 34,698,400 (35,266,560) | 34,698,400 (35,201,024) 34,698,400 (35,201,024) 34,698,400 (35,196,928) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,802,304) 21,347,168 (8,826,880) 21,347,168 (8,822,784) | 21,347,168 (8,802,304) 21,347,168 (8,822,784) 21,347,168 (8,818,688) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,133,696) | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,141,888) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,201,024) 34,698,400 (35,196,928) | 34,698,400 (35,192,832) 34,698,400 (35,209,216) 34,698,400 (35,196,928) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,818,688) 21,347,168 (8,822,784) 21,347,168 (8,826,880) | 21,347,168 (8,822,784) 21,347,168 (8,826,880) 21,347,168 (8,830,976) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9580544 before, 40718336 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9658368 before, 40800256 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9486336 before, 40628224 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9695232 before, 40833024 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9719808 before, 40861696 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9564160 before, 40701952 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9666560 before, 44867584 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9551872 before, 44748800 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7053 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9818112 before, 45084672 after, 35266560 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9977856 before, 45178880 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9449472 before, 44650496 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9461760 before, 44658688 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9531392 before, 18333696 after, 8802304 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9523200 before, 18350080 after, 8826880 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9547776 before, 18370560 after, 8822784 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9621504 before, 18423808 after, 8802304 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9699328 before, 18522112 after, 8822784 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9699328 before, 18518016 after, 8818688 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9568256 before, 40706048 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9617408 before, 40759296 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9588736 before, 40722432 after, 31133696 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9682944 before, 40820736 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9711616 before, 40853504 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9596928 before, 40738816 after, 31141888 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9687040 before, 44883968 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9740288 before, 44941312 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9777152 before, 44974080 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9576448 before, 44769280 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7042 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9883648 before, 45092864 after, 35209216 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9789440 before, 44986368 after, 35196928 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9367552 before, 18186240 after, 8818688 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9478144 before, 18300928 after, 8822784 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9498624 before, 18325504 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9461760 before, 18284544 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9506816 before, 18333696 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1766 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9494528 before, 18325504 after, 8830976 grown, in 4096-byte pages)
```
