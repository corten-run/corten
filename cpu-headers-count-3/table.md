## What a request costs: `6b3b19365` against `3fcc18ca9`

**Declared measured: these counts are reported and decide nothing.** As counted they would pass. Read from the description: `Request path: measured`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,061 | 13,082 | +21 | +0.161% | 13061 13061 13061 (0.6 s; others 0 in 1) | 13082 13082 13082 (0.5 s; others 0 in 1) |  |
| `post` | 10,966 | 10,357 | -609 | -5.554% | 10966 10966 10966 (0.6 s; others 0 in 1) | 10357 10357 10357 (0.7 s; others 0 in 1) |  |
| `post-absolute` | 13,778 | 13,159 | -619 | -4.493% | 13778 13778 13778 (0.6 s; others 0 in 1) | 13159 13159 13159 (0.7 s; others 0 in 1) |  |
| `unstaged` | 9,930 | 9,953 | +23 | +0.232% | 9930 9930 9931 (0.6 s; others 0 in 1) | 9953 9953 9953 (0.6 s; others 0 in 1) |  |
| `pipeline` | 8,649 | 8,671 | +22 | +0.254% | 8649 8650 8649 (0.7 s; others 0 in 1) | 8672 8671 8671 (0.6 s; others 0 in 1) |  |
| `text` | 14,137 | 14,153 | +16 | +0.113% | 14137 14137 14137 (0.6 s; others 0 in 1) | 14153 14153 14153 (0.7 s; others 0 in 1) |  |
| `page` | 27,338 | 27,354 | +16 | +0.059% | 27338 27338 27338 (0.6 s; others 0 in 1) | 27354 27354 27354 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,513 | 19,529 | +16 | +0.082% | 19513 19513 19513 (0.7 s; others 0 in 1) | 19529 19529 19529 (0.7 s; others 0 in 1) |  |
| `page-public` | 32,036 | 32,052 | +16 | +0.050% | 32036 32037 32036 (0.7 s; others 0 in 1) | 32052 32052 32052 (0.5 s; others 0 in 1) |  |
| `prefill-f32` | 19,210 | 19,230 | +20 | +0.104% | 19210 19210 19211 (0.7 s; others 0 in 1) | 19230 19230 19230 (0.6 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,250 | 19,276 | +26 | +0.135% | 19250 19250 19250 (0.7 s; others 0 in 1) | 19276 19276 19276 (0.7 s; others 0 in 1) |  |
| `prefill-f64` | 20,073 | 20,094 | +21 | +0.105% | 20073 20073 20073 (0.6 s; others 0 in 1) | 20094 20094 20093 (0.6 s; others 0 in 1) |  |
| `get-browser` | 19,594 | 19,616 | +22 | +0.112% | 19594 19595 19594 (0.6 s; others 0 in 1) | 19616 19616 19616 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,202 | 22,219 | +17 | +0.077% | 22202 22202 22202 (0.7 s; others 0 in 1) | 22219 22219 22219 (0.6 s; others 0 in 1) |  |
| `page-browser` | 205,811 | 205,803 | -8 | -0.004% | 205811 205811 205810 (0.9 s; others 0 in 1) | 205803 205802 205803 (1.0 s; others 255 in 1) |  |
| `get-any` | 12,977 | 13,000 | +23 | +0.177% | 12978 12977 12977 (0.6 s; others 0 in 1) | 13001 13000 13000 (0.7 s; others 0 in 1) |  |
| `unstaged-any` | 9,846 | 9,870 | +24 | +0.244% | 9846 9846 9846 (0.7 s; others 0 in 1) | 9870 9870 9870 (0.6 s; others 0 in 1) |  |
| `get-any-last` | 19,767 | 19,795 | +28 | +0.142% | 19767 19767 19767 (0.6 s; others 0 in 1) | 19795 19795 19795 (0.6 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,397 | 15,424 | +27 | +0.175% | 15397 15397 15397 (0.6 s; others 0 in 1) | 15424 15424 15424 (0.6 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,991 | 10,015 | +24 | +0.240% | 9991 9991 9992 (0.7 s; others 0 in 1) | 10015 10015 10016 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,946 | 22,970 | +24 | +0.105% | 22946 22946 22946 (0.6 s; others 0 in 1) | 22970 22970 22970 (0.6 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,090 | 23,113 | +23 | +0.100% | 23090 23090 23089 (0.7 s; others 0 in 1) | 23113 23113 23113 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,854 | 9,878 | +24 | +0.244% | 9854 9854 9854 (0.6 s; others 0 in 1) | 9878 9878 9878 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,993 | 10,016 | +23 | +0.230% | 9993 9993 9994 (0.6 s; others 0 in 1) | 10016 10016 10016 (0.6 s; others 0 in 1) |  |
| `unstaged-fields` | 12,035 | 12,061 | +26 | +0.216% | 12035 12035 12035 (0.7 s; others 0 in 1) | 12061 12061 12061 (0.6 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,306 | 9,328 | +22 | +0.236% | 9306 9306 9306 (0.7 s; others 0 in 1) | 9328 9328 9328 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,026 | 8,048 | +22 | +0.274% | 8026 8026 8026 (0.7 s; others 0 in 1) | 8048 8048 8048 (0.7 s; others 0 in 1) |  |
| `media` | 14,030 | 14,046 | +16 | +0.114% | 14030 14030 14030 (0.7 s; others 0 in 1) | 14046 14046 14046 (0.7 s; others 0 in 1) |  |
| `media-stream` | 16,353 | 16,374 | +21 | +0.128% | 16353 16353 16353 (0.6 s; others 0 in 1) | 16374 16374 16374 (0.7 s; others 0 in 1) |  |
| `json` | 14,394 | 14,410 | +16 | +0.111% | 14394 14393 14394 (0.7 s; others 0 in 1) | 14410 14410 14410 (0.7 s; others 0 in 1) |  |
| `json-prose` | 20,673 | 20,689 | +16 | +0.077% | 20673 20673 20673 (0.7 s; others 0 in 1) | 20689 20689 20689 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 8,379 | 8,273 | -106 | -1.265% | 8379 8379 8379 (0.7 s; others 0 in 1) | 8273 8273 8273 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,874 | 9,117 | -757 | -7.667% | 9874 9874 9874 (0.7 s; others 0 in 1) | 9118 9117 9117 (0.7 s; others 0 in 1) |  |
| `json-read-nginx` | 11,043 | 9,863 | -1,180 | -10.686% | 11043 11043 11043 (0.6 s; others 0 in 1) | 9863 9863 9863 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 13,251 | 11,108 | -2,143 | -16.172% | 13251 13251 13251 (0.7 s; others 0 in 1) | 11108 11108 11108 (0.7 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,230 | 11,678 | -2,552 | -17.934% | 14230 14230 14230 (0.7 s; others 0 in 1) | 11678 11678 11679 (0.6 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,589 | 18,634 | +45 | +0.242% | 18589 18588 18589 (0.7 s; others 0 in 1) | 18634 18634 18635 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 16,268 | 12,726 | -3,542 | -21.773% | 16268 16268 16268 (0.6 s; others 0 in 1) | 12726 12726 12726 (0.6 s; others 0 in 1) |  |
| `json-read-corten` | 16,317 | 12,768 | -3,549 | -21.750% | 16317 16316 16317 (0.7 s; others 0 in 1) | 12768 12769 12768 (0.7 s; others 0 in 1) |  |
| `json-read-identity` | 15,845 | 12,489 | -3,356 | -21.180% | 15845 15845 15845 (0.7 s; others 0 in 1) | 12489 12489 12488 (0.6 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 16,899 | 13,088 | -3,811 | -22.552% | 16898 16899 16899 (0.7 s; others 0 in 1) | 13088 13088 13088 (0.5 s; others 0 in 1) |  |
| `json-read-api-key` | 14,553 | 14,578 | +25 | +0.172% | 14553 14553 14553 (0.5 s; others 0 in 1) | 14578 14578 14578 (0.7 s; others 0 in 1) |  |
| `json-read-wide` | 20,638 | 15,523 | -5,115 | -24.784% | 20638 20638 20638 (0.6 s; others 0 in 1) | 15523 15523 15523 (0.5 s; others 0 in 1) |  |
| `json-write` | 10,904 | 10,692 | -212 | -1.944% | 10904 10904 10904 (0.7 s; others 0 in 1) | 10692 10692 10692 (0.7 s; others 0 in 1) |  |
| `json-write-origin` | 13,460 | 13,107 | -353 | -2.623% | 13460 13460 13460 (0.6 s; others 0 in 1) | 13107 13107 13107 (0.6 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,008 | 18,315 | -693 | -3.646% | 19008 19008 19008 (0.6 s; others 0 in 1) | 18315 18315 18315 (0.7 s; others 0 in 1) |  |
| `json-write-cookie` | 11,564 | 11,032 | -532 | -4.600% | 11564 11564 11564 (0.7 s; others 0 in 1) | 11032 11032 11032 (0.6 s; others 0 in 1) |  |
| `json-write-api-key` | 17,516 | 17,540 | +24 | +0.137% | 17516 17516 17516 (0.7 s; others 0 in 1) | 17540 17540 17541 (0.6 s; others 0 in 1) |  |
| `json-write-browser` | 25,109 | 25,129 | +20 | +0.080% | 25109 25109 25109 (0.7 s; others 0 in 1) | 25129 25129 25129 (0.6 s; others 0 in 1) |  |
| `json-value` | 417,584 | 417,331 | -253 | -0.061% | 417584 417585 417584 (1.8 s; others 491 in 1) | 417333 417331 417331 (1.7 s; others 236 in 1) |  |
| `post-fields` | 17,294 | 17,319 | +25 | +0.145% | 17294 17294 17294 (0.6 s; others 0 in 1) | 17319 17319 17319 (0.7 s; others 0 in 1) |  |
| `post-api-key` | 17,550 | 17,567 | +17 | +0.097% | 17550 17550 17550 (0.7 s; others 0 in 1) | 17567 17567 17567 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,148 | 17,168 | +20 | +0.117% | 17148 17148 17148 (0.7 s; others 0 in 1) | 17168 17168 17168 (0.7 s; others 0 in 1) |  |
| `cookie-path` | 18,032 | 18,053 | +21 | +0.116% | 18032 18032 18032 (0.7 s; others 0 in 1) | 18054 18053 18053 (0.7 s; others 0 in 1) |  |
| `redirect-target` | 19,977 | 19,993 | +16 | +0.080% | 19977 19977 19977 (0.6 s; others 0 in 1) | 19993 19993 19993 (0.7 s; others 0 in 1) |  |
| `rebuilt-json` | 15,074 | 15,090 | +16 | +0.106% | 15074 15074 15074 (0.7 s; others 0 in 1) | 15090 15090 15090 (0.6 s; others 0 in 1) |  |
| `static-get` | 19,842 | 19,853 | +11 | +0.055% | 19842 19842 19843 (0.7 s; others 0 in 1) | 19853 19853 19853 (0.7 s; others 0 in 1) |  |
| `static-range` | 21,108 | 21,115 | +7 | +0.033% | 21108 21108 21108 (0.7 s; others 0 in 1) | 21115 21115 21115 (0.6 s; others 0 in 1) |  |
| `static-match-range` | 22,522 | 22,523 | +1 | +0.004% | 22522 22522 22522 (0.7 s; others 0 in 1) | 22523 22523 22523 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,543 | 22,548 | +5 | +0.022% | 22546 22543 22543 (0.6 s; others 0 in 1) | 22548 22548 22548 (0.6 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,701 | 22,702 | +1 | +0.004% | 22701 22701 22701 (0.7 s; others 0 in 1) | 22702 22702 22702 (0.6 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,263 | 23,265 | +2 | +0.009% | 23263 23263 23263 (0.6 s; others 0 in 1) | 23265 23265 23265 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 18,423 | 18,430 | +7 | +0.038% | 18425 18423 18423 (0.7 s; others 0 in 1) | 18430 18430 18430 (0.7 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,036 | 19,043 | +7 | +0.037% | 19036 19036 19036 (0.7 s; others 0 in 1) | 19043 19043 19043 (0.7 s; others 0 in 1) |  |
| `static-304-zstd` | 20,199 | 20,211 | +12 | +0.059% | 20199 20199 20199 (0.7 s; others 0 in 1) | 20211 20211 20211 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,208 | 22,216 | +8 | +0.036% | 22208 22208 22208 (0.7 s; others 0 in 1) | 22216 22216 22216 (0.6 s; others 0 in 1) |  |
| `screen-json` | 18,725 | 18,736 | +11 | +0.059% | 18725 18725 18725 (0.6 s; others 0 in 1) | 18736 18736 18736 (0.7 s; others 0 in 1) |  |
| `post-chunked` | 20,133 | 19,294 | -839 | -4.167% | 20133 20133 20133 (0.7 s; others 0 in 1) | 19294 19294 19294 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,934 | 46,102 | -832 | -1.773% | 46934 46934 46934 (0.7 s; others 0 in 1) | 46102 46102 46102 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,107 | 15,140 | +33 | +0.218% | 15107 15107 15107 (0.7 s; others 0 in 1) | 15140 15140 15139 (0.7 s; others 0 in 1) |  |
| `options-star` | 15,068 | 15,083 | +15 | +0.100% | 15068 15068 15068 (0.6 s; others 0 in 1) | 15083 15083 15083 (0.6 s; others 0 in 1) |  |
| `connect-tunnel` | 20,507 | 20,428 | -79 | -0.385% | 20507 20510 20498 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20376873 + 130291; 240/1000, 20380054 + 130301; 240/1000, 20367358 + 130291; 240/1000) | 20451 20428 20425 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20320921 + 130291; 240/1000, 20297201 + 130301; 240/1000, 20294252 + 130291; 240/1000) |  |
| `connect-portless` | 20,668 | 20,595 | -73 | -0.353% | 20680 20664 20668 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20549949 + 130291; 240/1000, 20534108 + 130291; 240/1000, 20537228 + 130301; 240/1000) | 20613 20595 20585 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20482866 + 130300; 240/1000, 20464569 + 130301; 240/1000, 20454406 + 130301; 240/1000) |  |
| `empty-leading-lines` | 14,652 | 14,662 | +10 | +0.068% | 14654 14652 14636 (4.1 s; others 130735 in 1; serving + others per window; warm/count watch frees: 14523131 + 130735; 240/1000, 14521209 + 130734; 240/1000, 14504909 + 130734; 240/1000) | 14673 14662 14660 (4.2 s; others 137598 in 1; serving + others per window; warm/count watch frees: 14542123 + 130735; 240/1000, 14530923 + 130643; 240/1000, 14522437 + 137598; 240/1000) |  |
| `long-method-head` | 22,328 | 22,356 | +28 | +0.125% | 22343 22328 22327 (4.1 s; others 128254 in 1; serving + others per window; warm/count watch frees: 22215011 + 128059; 240/1000, 22199886 + 128144; 240/1000, 22198352 + 128254; 240/1000) | 22364 22351 22356 (4.1 s; others 129988 in 1; serving + others per window; warm/count watch frees: 22236138 + 128199; 240/1000, 22222185 + 128322; 240/1000, 22225896 + 129988; 240/1000) |  |
| `short-method-head` | 15,397 | 15,411 | +14 | +0.091% | 15402 15397 15384 (4.1 s; others 129954 in 1; serving + others per window; warm/count watch frees: 15272036 + 129954; 240/1000, 15267164 + 129737; 240/1000, 15255747 + 128199; 240/1000) | 15421 15408 15411 (4.0 s; others 128199 in 1; serving + others per window; warm/count watch frees: 15293325 + 128114; 240/1000, 15279927 + 128199; 240/1000, 15282749 + 128199; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,651 | 44,697 | +46 | +0.103% | 44651 44659 44645 (5.2 s; others 153350 in 1; serving + others per window; warm/count watch frees: 44497379 + 153147; 240/1000, 44505222 + 153350; 240/1000, 44492180 + 153240; 240/1000) | 44706 44697 44676 (5.2 s; others 153295 in 1; serving + others per window; warm/count watch frees: 44552806 + 153073; 240/1000, 44543812 + 153295; 240/1000, 44523015 + 153134; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,634 | 44,735 | +101 | +0.226% | 44643 44634 44613 (5.0 s; others 153189 in 1; serving + others per window; warm/count watch frees: 44490221 + 153075; 240/1000, 44480371 + 153189; 240/1000, 44460479 + 153000; 240/1000) | 44855 44735 44687 (6.3 s; others 154513 in 1; serving + others per window; warm/count watch frees: 44700448 + 154513; 240/1000, 44594153 + 141295; 240/1000, 44534026 + 153092; 240/1000) |  |
| `many-request-fields` | 32,449 | 32,463 | +14 | +0.043% | 32449 32457 32447 (4.1 s; others 130738 in 1; serving + others per window; warm/count watch frees: 32317909 + 130738; 240/1000, 32325895 + 130734; 240/1000, 32315856 + 130678; 240/1000) | 32492 32463 32459 (4.2 s; others 130846 in 1; serving + others per window; warm/count watch frees: 32361561 + 130735; 240/1000, 32332597 + 130846; 240/1000, 32328559 + 130788; 240/1000) |  |
| `unstaged-any-long-split` | 31,417 | 31,457 | +40 | +0.127% | 31416 31417 31417 (3.8 s; others 1020 in 1) | 31457 31457 31457 (3.9 s; others 1020 in 1) |  |
| `close` | 23,204 | 23,037 | -167 | -0.720% | 23204 23136 23666 (2.3 s; others 136482 in 1; serving + others per window; warm/count watch frees: 23075208 + 128629; 240/1000, 22999660 + 136400; 240/1000, 23529485 + 136482; 240/1000) | 23839 23034 23037 (2.2 s; others 137662 in 1; serving + others per window; warm/count watch frees: 23701605 + 137662; 240/1000, 22903900 + 130345; 240/1000, 22906839 + 130336; 240/1000) |  |
| `switch` | 37,216 | 37,180 | -36 | -0.097% | 37238 37213 37216 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37101305 + 136449; 240/1000, 37076849 + 136459; 240/1000, 37079800 + 136449; 240/1000) | 37195 37173 37180 (2.1 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37058678 + 136458; 240/1000, 37036527 + 136459; 240/1000, 37043426 + 136459; 240/1000) |  |
| `get-log` | 15,202 | 15,218 | +16 | +0.105% | 15202 15202 15202 (0.6 s; others 0 in 1) | 15218 15218 15218 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,061 | 13,082 | +21 | +0.161% | 13061 13061 13061 (0.6 s; others 0 in 1) | 13082 13082 13082 (0.6 s; others 0 in 1) |  |
| `post-own` | 10,966 | 10,357 | -609 | -5.554% | 10966 10966 10966 (0.7 s; others 0 in 1) | 10357 10357 10357 (0.6 s; others 0 in 1) |  |
| `unstaged-own` | 9,930 | 9,953 | +23 | +0.232% | 9930 9930 9931 (0.6 s; others 0 in 1) | 9953 9953 9952 (0.5 s; others 0 in 1) |  |
| `pipeline-own` | 8,649 | 8,672 | +23 | +0.266% | 8649 8649 8649 (0.5 s; others 0 in 1) | 8671 8672 8672 (0.6 s; others 0 in 1) |  |
| `get-browser-own` | 19,595 | 19,616 | +21 | +0.107% | 19595 19595 19595 (0.7 s; others 0 in 1) | 19616 19616 19616 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 205,811 | 205,802 | -9 | -0.004% | 205810 205811 205811 (0.9 s; others 0 in 1) | 205802 205803 205802 (1.0 s; others 255 in 1) |  |
| `unstaged-any-long-own` | 22,945 | 22,969 | +24 | +0.105% | 22945 22945 22945 (0.6 s; others 0 in 1) | 22969 22969 22969 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,417 | 31,457 | +40 | +0.127% | 31417 31417 31417 (3.8 s; others 1020 in 1) | 31457 31457 31457 (3.9 s; others 1020 in 1) |  |
| `post-chunked-own` | 20,133 | 19,294 | -839 | -4.167% | 20133 20133 20133 (0.7 s; others 0 in 1) | 19294 19294 19294 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,934 | 46,102 | -832 | -1.773% | 46934 46934 46934 (0.7 s; others 0 in 1) | 46102 46102 46102 (0.7 s; others 0 in 1) |  |
| `close-own` | 23,139 | 23,043 | -96 | -0.415% | 23144 23139 23127 (2.1 s; others 128628 in 1; serving + others per window; warm/count watch frees: 23015270 + 128628; 240/1000, 23010472 + 128628; 240/1000, 22998714 + 128619; 240/1000) | 23049 23043 23041 (2.0 s; others 130345 in 1; serving + others per window; warm/count watch frees: 22918853 + 130345; 240/1000, 22912458 + 130336; 240/1000, 22910831 + 130334; 240/1000) |  |
| `switch-own` | 37,221 | 37,179 | -42 | -0.113% | 37239 37208 37221 (2.2 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37102985 + 136458; 240/1000, 37071478 + 136459; 240/1000, 37084599 + 136459; 240/1000) | 37200 37179 37179 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37064004 + 136448; 240/1000, 37042859 + 136459; 240/1000, 37042864 + 136449; 240/1000) |  |
| `get-10-own` | 15,107 | 15,140 | +33 | +0.218% | 15107 15107 15107 (0.6 s; others 0 in 1) | 15140 15140 15139 (0.6 s; others 0 in 1) |  |
| `options-star-own` | 15,068 | 15,083 | +15 | +0.100% | 15068 15068 15068 (0.6 s; others 0 in 1) | 15083 15083 15083 (0.7 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,506 | 20,432 | -74 | -0.361% | 20510 20495 20506 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20380049 + 130301; 240/1000, 20365044 + 130291; 240/1000, 20375963 + 130290; 240/1000) | 20443 20432 20431 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20312976 + 130291; 240/1000, 20302030 + 130301; 240/1000, 20301148 + 130291; 240/1000) |  |
| `connect-portless-own` | 20,673 | 20,585 | -88 | -0.426% | 20691 20671 20673 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20560650 + 130301; 240/1000, 20540443 + 130301; 240/1000, 20542700 + 130301; 240/1000) | 20601 20585 20583 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20470846 + 130301; 240/1000, 20455189 + 130291; 240/1000, 20452737 + 130291; 240/1000) |  |
| `empty-leading-lines-own` | 14,651 | 14,667 | +16 | +0.109% | 14656 14651 14640 (4.1 s; others 130734 in 1; serving + others per window; warm/count watch frees: 14525488 + 130682; 240/1000, 14520142 + 130734; 240/1000, 14509708 + 130734; 240/1000) | 14672 14667 14651 (4.0 s; others 136842 in 1; serving + others per window; warm/count watch frees: 14541276 + 130792; 240/1000, 14529825 + 136842; 240/1000, 14519891 + 130696; 240/1000) |  |
| `long-method-head-own` | 22,334 | 22,348 | +14 | +0.063% | 22336 22332 22334 (4.0 s; others 128199 in 1; serving + others per window; warm/count watch frees: 22207927 + 128169; 240/1000, 22203676 + 128199; 240/1000, 22206063 + 128199; 240/1000) | 22371 22348 22347 (4.1 s; others 129786 in 1; serving + others per window; warm/count watch frees: 22243226 + 128169; 240/1000, 22218547 + 129676; 240/1000, 22217147 + 129786; 240/1000) |  |
| `short-method-head-own` | 15,388 | 15,405 | +17 | +0.110% | 15402 15388 15381 (3.9 s; others 128199 in 1; serving + others per window; warm/count watch frees: 15274117 + 128059; 240/1000, 15259668 + 128198; 240/1000, 15252332 + 128199; 240/1000) | 15429 15405 15399 (4.1 s; others 128224 in 1; serving + others per window; warm/count watch frees: 15300665 + 128224; 240/1000, 15276875 + 128199; 240/1000, 15270735 + 128144; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,640 | 44,713 | +73 | +0.164% | 44643 44640 44640 (5.1 s; others 153338 in 1; serving + others per window; warm/count watch frees: 44489883 + 153166; 240/1000, 44486863 + 153170; 240/1000, 44486787 + 153338; 240/1000) | 44713 44705 44724 (5.1 s; others 153204 in 1; serving + others per window; warm/count watch frees: 44560086 + 153079; 240/1000, 44551689 + 153204; 240/1000, 44570468 + 153153; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,637 | 44,693 | +56 | +0.125% | 44645 44628 44637 (5.1 s; others 153350 in 1; serving + others per window; warm/count watch frees: 44491996 + 153039; 240/1000, 44474331 + 153170; 240/1000, 44484063 + 153350; 240/1000) | 44704 44693 44689 (5.0 s; others 153189 in 1; serving + others per window; warm/count watch frees: 44550737 + 153113; 240/1000, 44540273 + 153189; 240/1000, 44536278 + 153094; 240/1000) |  |
| `many-request-fields-own` | 32,453 | 32,461 | +8 | +0.025% | 32458 32453 32441 (4.0 s; others 137857 in 1; serving + others per window; warm/count watch frees: 32327646 + 130792; 240/1000, 32315177 + 137857; 240/1000, 32310178 + 130733; 240/1000) | 32484 32461 32461 (4.0 s; others 130682 in 1; serving + others per window; warm/count watch frees: 32353489 + 130682; 240/1000, 32329858 + 130679; 240/1000, 32330361 + 130679; 240/1000) |  |
| `json-compressed-own` | 102,143 | 101,638 | -505 | -0.494% | 102142 102143 102143 (0.8 s; others 0 in 1) | 101639 101638 101638 (0.9 s; others 0 in 1) |  |
| `get-handed-own` | 13,061 | 13,082 | +21 | +0.161% | 13061 13061 13061 (0.7 s; others 0 in 1) | 13082 13082 13082 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,310 | 17,338 | +28 | +0.162% | 17310 17310 17310 (0.7 s; others 0 in 1) | 17338 17338 17338 (0.6 s; others 0 in 1) |  |
| `reset-own` | 23,487 | 23,523 | +36 | +0.153% | 23493 23487 23431 (2.9 s; others 152964 in 1; serving + others per window; warm/count watch frees: 23340914 + 152167; 240/1000, 23334102 + 152964; 240/1000, 23277998 + 152921; 240/1000) | 23523 23525 23489 (2.9 s; others 152111 in 1; serving + others per window; warm/count watch frees: 23371277 + 152111; 240/1000, 23373498 + 151524; 240/1000, 23337585 + 151541; 240/1000) |  |
| `unsendable-head-own` | 16,652 | 16,668 | +16 | +0.096% | 16662 16650 16652 (1.8 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16531713 + 130413; 240/1000, 16519973 + 130210; 240/1000, 16522193 + 130210; 240/1000) | 16709 16668 16667 (1.9 s; others 130423 in 1; serving + others per window; warm/count watch frees: 16578769 + 130423; 240/1000, 16537580 + 130210; 240/1000, 16536762 + 130210; 240/1000) |  |
| `quiet-timeout-own` | 29,424 | 29,445 | +21 | +0.071% | 29438 29424 29420 (7.1 s; others 309814 in 1; serving + others per window; warm/count watch frees: 29128313 + 309814; 240/1000, 29116186 + 307465; 240/1000, 29112630 + 306901; 240/1000) | 29465 29445 29444 (7.1 s; others 307556 in 1; serving + others per window; warm/count watch frees: 29158023 + 306754; 240/1000, 29137564 + 307556; 240/1000, 29137359 + 306784; 240/1000) |  |
| `quiet-timeout-10-own` | 26,167 | 26,206 | +39 | +0.149% | 26167 26170 26161 (7.1 s; others 306955 in 1; serving + others per window; warm/count watch frees: 25859552 + 306955; 240/1000, 25862958 + 306751; 240/1000, 25854821 + 306535; 240/1000) | 26222 26206 26196 (7.1 s; others 307350 in 1; serving + others per window; warm/count watch frees: 25914365 + 307350; 240/1000, 25899339 + 306865; 240/1000, 25889433 + 306820; 240/1000) |  |
| `idle-feed-own` | 33,903 | 33,930 | +27 | +0.080% | 33901 33903 33903 (3.4 s; others 136791 in 1; serving + others per window; warm/count watch frees: 33765442 + 135824; 240/1000, 33765867 + 136774; 240/1000, 33766456 + 136791; 240/1000) | 33930 33929 33931 (3.5 s; others 137069 in 1; serving + others per window; warm/count watch frees: 33793340 + 136737; 240/1000, 33792525 + 136792; 240/1000, 33793644 + 137069; 240/1000) |  |
| `half-close-reply-own` | 28,833 | 28,860 | +27 | +0.094% | 28846 28829 28833 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 28715478 + 130334; 240/1000, 28698168 + 130344; 240/1000, 28702322 + 130345; 240/1000) | 28873 28860 28857 (2.0 s; others 130335 in 1; serving + others per window; warm/count watch frees: 28742753 + 130334; 240/1000, 28729213 + 130334; 240/1000, 28726911 + 130335; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,093 | 26,120 | +27 | +0.103% | 26093 26093 26092 (task only; thread totals for context; 9.3 s; others 389690 in 1; serving + others per window; warm/count watch frees: 38673777 + 387481; 240/1000, 38700127 + 389690; 240/1000, 38549892 + 389042; 240/1000) | 26119 26120 26120 (task only; thread totals for context; 9.3 s; others 388665 in 1; serving + others per window; warm/count watch frees: 38592881 + 387945; 240/1000, 38624399 + 388665; 240/1000, 38515026 + 388258; 240/1000) |  |
| `closing-drain-own` | 26,053 | 26,115 | +62 | +0.238% | 26061 26053 25822 (2.0 s; others 136411 in 1; serving + others per window; warm/count watch frees: 25932308 + 128628; 240/1000, 25916756 + 136411; 240/1000, 25686030 + 136411; 240/1000) | 26115 25998 26214 (2.0 s; others 130345 in 1; serving + others per window; warm/count watch frees: 25984844 + 130335; 240/1000, 25867850 + 130345; 240/1000, 26083367 + 130335; 240/1000) |  |
| `body-reset-own` | 42,942 | 42,968 | +26 | +0.061% | 42945 42942 42942 (5.3 s; others 127176 in 1; serving + others per window; warm/count watch frees: 42818018 + 127176; 240/1000, 42815733 + 126287; 240/1000, 42816148 + 126333; 240/1000) | 42968 42968 42968 (5.2 s; others 126386 in 1; serving + others per window; warm/count watch frees: 42841742 + 126312; 240/1000, 42841688 + 126386; 240/1000, 42841924 + 126348; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,169 | 125,497 | +328 | +0.262% | 125223 125169 125158 (2.2 s; others 157686 in 1; serving + others per window; warm/count watch frees: 125070745 + 152752; 240/1000, 125016669 + 152795; 240/1000, 124999839 + 157686; 240/1000) | 125537 125497 125479 (2.4 s; others 152795 in 1; serving + others per window; warm/count watch frees: 125386057 + 150999; 240/1000, 125344568 + 152795; 240/1000, 125328304 + 150998; 240/1000) |  |
| `text-planned` | 8,808 | 8,699 | -109 | -1.238% | 8807 8808 8808 (0.7 s; others 0 in 1) | 8699 8699 8698 (0.7 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,468 | 9,032 | -436 | -4.605% | 9468 9468 9468 (0.7 s; others 0 in 1) | 9032 9032 9032 (0.6 s; others 0 in 1) |  |
| `words-deadline` | 10,505 | 10,396 | -109 | -1.038% | 10505 10505 10505 (0.6 s; others 0 in 1) | 10396 10396 10396 (0.5 s; others 0 in 1) |  |
| `words-compression` | 9,603 | 9,118 | -485 | -5.051% | 9603 9603 9603 (0.6 s; others 0 in 1) | 9118 9118 9119 (0.7 s; others 0 in 1) |  |
| `words-origins` | 8,807 | 8,698 | -109 | -1.238% | 8807 8808 8807 (0.7 s; others 0 in 1) | 8698 8698 8698 (0.7 s; others 0 in 1) |  |
| `words-error-pages` | 13,881 | 13,897 | +16 | +0.115% | 13881 13881 13881 (0.7 s; others 0 in 1) | 13897 13897 13897 (0.7 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,218 | 6,238 | +20 | +0.322% | 6218 6218 6218 (0.7 s; others 0 in 1) | 6238 6238 6238 (0.7 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,631 | 10,650 | +19 | +0.179% | 10631 10631 10631 (0.6 s; others 0 in 1) | 10650 10650 10651 (0.6 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,501 | 7,520 | +19 | +0.253% | 7501 7501 7500 (0.6 s; others 0 in 1) | 7520 7520 7520 (0.6 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,707 | 11,720 | +13 | +0.111% | 11707 11707 11707 (0.6 s; others 0 in 1) | 11720 11720 11720 (0.7 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,218 | 6,238 | +20 | +0.322% | 6218 6218 6218 (0.7 s; others 0 in 1) | 6238 6238 6238 (0.7 s; others 0 in 1) |  |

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
| `json-read-wide` | 9.00 | 7.00 | -2,000 in 1,000 | -22.22% | 9,000 and 9,000 frees | 7,000 and 7,000 frees |  |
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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,141,888) 30,698,400 (31,141,888) 30,698,400 (31,141,888) | 30,698,400 (31,141,888) 30,698,400 (31,141,888) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,201,024) 34,698,400 (35,196,928) | 34,698,400 (35,196,928) 34,698,400 (35,192,832) 34,698,400 (35,196,928) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,347,168 (8,814,592) 21,347,168 (8,826,880) | 21,347,168 (8,830,976) 21,347,168 (8,818,688) 21,355,360 (8,843,264) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,145,984) 30,698,400 (31,141,888) | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,141,888) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,201,024) 34,698,400 (35,196,928) 34,698,400 (35,196,928) | 34,698,400 (35,201,024) 34,698,400 (35,201,024) 34,698,400 (35,201,024) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,347,168 (8,822,784) 21,347,168 (8,822,784) | 21,347,168 (8,826,880) 21,347,168 (8,826,880) 21,347,168 (8,830,976) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10108928 before, 41250816 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10235904 before, 41377792 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10354688 before, 41496576 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10240000 before, 41381888 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10379264 before, 41521152 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10305536 before, 41443328 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10391552 before, 45588480 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10231808 before, 45432832 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10407936 before, 45604864 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10117120 before, 45314048 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10113024 before, 45305856 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10264576 before, 45461504 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10444800 before, 19267584 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10067968 before, 18882560 after, 8814592 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10362880 before, 19189760 after, 8826880 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1766 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10354688 before, 19185664 after, 8830976 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10465280 before, 19283968 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 3: 21355360 live bytes; resident 1769 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10088448 before, 18931712 after, 8843264 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10194944 before, 41332736 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10334208 before, 41480192 after, 31145984 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10375168 before, 41517056 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9977856 before, 41115648 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10588160 before, 41730048 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10399744 before, 41541632 after, 31141888 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10428416 before, 45629440 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10272768 before, 45469696 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10072064 before, 45268992 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10231808 before, 45432832 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10534912 before, 45735936 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10383360 before, 45584384 after, 35201024 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10313728 before, 19136512 after, 8822784 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10498048 before, 19320832 after, 8822784 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10362880 before, 19185664 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10170368 before, 18997248 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10117120 before, 18944000 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1766 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10584064 before, 19415040 after, 8830976 grown, in 4096-byte pages)
```
