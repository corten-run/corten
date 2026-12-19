## What a request costs: `5c931ffa3` against `2f2f139a9`

**Declared measured: these counts are reported and decide nothing.** As counted they would pass. Read from the description: `Request path: measured`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,061 | 13,082 | +21 | +0.161% | 13061 13061 13061 (0.7 s; others 0 in 1) | 13082 13082 13082 (0.5 s; others 0 in 1) |  |
| `post` | 10,966 | 10,358 | -608 | -5.544% | 10967 10966 10966 (0.7 s; others 0 in 1) | 10359 10358 10358 (0.6 s; others 0 in 1) |  |
| `post-absolute` | 13,778 | 13,160 | -618 | -4.485% | 13778 13778 13778 (0.6 s; others 0 in 1) | 13160 13160 13160 (0.6 s; others 0 in 1) |  |
| `unstaged` | 9,930 | 9,953 | +23 | +0.232% | 9930 9930 9930 (0.6 s; others 0 in 1) | 9953 9953 9953 (0.6 s; others 0 in 1) |  |
| `pipeline` | 8,649 | 8,671 | +22 | +0.254% | 8649 8649 8649 (0.7 s; others 0 in 1) | 8671 8671 8671 (0.6 s; others 0 in 1) |  |
| `text` | 14,137 | 14,153 | +16 | +0.113% | 14137 14137 14137 (0.6 s; others 0 in 1) | 14153 14153 14153 (0.6 s; others 0 in 1) |  |
| `page` | 27,338 | 27,354 | +16 | +0.059% | 27338 27338 27338 (0.6 s; others 0 in 1) | 27354 27354 27354 (0.7 s; others 0 in 1) |  |
| `page-prose` | 19,514 | 19,530 | +16 | +0.082% | 19513 19514 19514 (0.5 s; others 0 in 1) | 19530 19530 19530 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,020 | 32,037 | +17 | +0.053% | 32021 32020 32020 (0.6 s; others 0 in 1) | 32037 32037 32036 (0.6 s; others 0 in 1) |  |
| `prefill-f32` | 19,210 | 19,230 | +20 | +0.104% | 19210 19210 19210 (0.5 s; others 0 in 1) | 19230 19230 19230 (0.5 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,250 | 19,275 | +25 | +0.130% | 19250 19250 19250 (0.6 s; others 0 in 1) | 19275 19275 19275 (0.6 s; others 0 in 1) |  |
| `prefill-f64` | 20,073 | 20,093 | +20 | +0.100% | 20073 20073 20073 (0.7 s; others 0 in 1) | 20093 20093 20093 (0.6 s; others 0 in 1) |  |
| `get-browser` | 19,594 | 19,616 | +22 | +0.112% | 19594 19594 19594 (0.6 s; others 0 in 1) | 19616 19616 19616 (0.7 s; others 0 in 1) |  |
| `text-browser` | 22,202 | 22,219 | +17 | +0.077% | 22202 22202 22202 (0.6 s; others 0 in 1) | 22219 22219 22219 (0.6 s; others 0 in 1) |  |
| `page-browser` | 205,841 | 205,803 | -38 | -0.018% | 205841 205841 205841 (0.9 s; others 0 in 1) | 205802 205803 205803 (0.9 s; others 0 in 1) |  |
| `get-any` | 12,977 | 13,001 | +24 | +0.185% | 12977 12977 12978 (0.6 s; others 0 in 1) | 13001 13001 13000 (0.6 s; others 0 in 1) |  |
| `unstaged-any` | 9,846 | 9,870 | +24 | +0.244% | 9847 9846 9846 (0.6 s; others 0 in 1) | 9870 9870 9870 (0.7 s; others 0 in 1) |  |
| `get-any-last` | 19,767 | 19,795 | +28 | +0.142% | 19767 19767 19767 (0.6 s; others 0 in 1) | 19795 19795 19795 (0.6 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,398 | 15,424 | +26 | +0.169% | 15398 15398 15398 (0.6 s; others 0 in 1) | 15425 15424 15424 (0.5 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,991 | 10,015 | +24 | +0.240% | 9991 9991 9991 (0.6 s; others 0 in 1) | 10015 10015 10015 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,946 | 22,969 | +23 | +0.100% | 22946 22946 22946 (0.6 s; others 0 in 1) | 22970 22969 22969 (0.6 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,089 | 23,113 | +24 | +0.104% | 23089 23089 23089 (0.6 s; others 0 in 1) | 23113 23113 23113 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,854 | 9,878 | +24 | +0.244% | 9854 9854 9854 (0.7 s; others 0 in 1) | 9878 9878 9878 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,993 | 10,015 | +22 | +0.220% | 9993 9993 9994 (0.5 s; others 0 in 1) | 10016 10015 10015 (0.6 s; others 0 in 1) |  |
| `unstaged-fields` | 12,035 | 12,061 | +26 | +0.216% | 12035 12035 12035 (0.5 s; others 0 in 1) | 12061 12061 12061 (0.7 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,307 | 9,328 | +21 | +0.226% | 9306 9307 9307 (0.5 s; others 0 in 1) | 9329 9328 9328 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,027 | 8,048 | +21 | +0.262% | 8027 8027 8026 (0.7 s; others 0 in 1) | 8048 8048 8049 (0.7 s; others 0 in 1) |  |
| `media` | 14,030 | 14,046 | +16 | +0.114% | 14030 14030 14030 (0.7 s; others 0 in 1) | 14046 14046 14046 (0.6 s; others 0 in 1) |  |
| `media-stream` | 16,353 | 16,374 | +21 | +0.128% | 16353 16353 16353 (0.7 s; others 0 in 1) | 16374 16374 16374 (0.7 s; others 0 in 1) |  |
| `json` | 14,393 | 14,409 | +16 | +0.111% | 14393 14393 14393 (0.6 s; others 0 in 1) | 14409 14409 14409 (0.6 s; others 0 in 1) |  |
| `json-prose` | 20,673 | 20,689 | +16 | +0.077% | 20673 20673 20673 (0.6 s; others 0 in 1) | 20689 20689 20689 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 8,379 | 8,273 | -106 | -1.265% | 8379 8379 8379 (0.5 s; others 0 in 1) | 8273 8273 8273 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,874 | 9,119 | -755 | -7.646% | 9874 9874 9874 (0.6 s; others 0 in 1) | 9119 9119 9119 (0.7 s; others 0 in 1) |  |
| `json-read-nginx` | 11,043 | 9,865 | -1,178 | -10.667% | 11044 11043 11043 (0.6 s; others 0 in 1) | 9864 9865 9865 (0.7 s; others 0 in 1) |  |
| `json-read-node` | 13,252 | 11,109 | -2,143 | -16.171% | 13252 13252 13251 (0.6 s; others 0 in 1) | 11109 11109 11109 (0.6 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,230 | 11,679 | -2,551 | -17.927% | 14230 14230 14230 (0.7 s; others 0 in 1) | 11679 11679 11679 (0.7 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,588 | 18,634 | +46 | +0.247% | 18588 18588 18588 (0.6 s; others 0 in 1) | 18634 18634 18634 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 16,268 | 12,727 | -3,541 | -21.767% | 16268 16268 16268 (0.6 s; others 0 in 1) | 12727 12727 12727 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 16,316 | 12,769 | -3,547 | -21.739% | 16316 16316 16316 (0.6 s; others 0 in 1) | 12769 12769 12769 (0.7 s; others 0 in 1) |  |
| `json-read-identity` | 15,844 | 12,490 | -3,354 | -21.169% | 15844 15844 15845 (0.6 s; others 0 in 1) | 12490 12490 12490 (0.6 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 16,898 | 13,089 | -3,809 | -22.541% | 16899 16898 16898 (0.5 s; others 0 in 1) | 13089 13089 13089 (0.5 s; others 0 in 1) |  |
| `json-read-api-key` | 14,553 | 14,578 | +25 | +0.172% | 14553 14553 14553 (0.7 s; others 0 in 1) | 14578 14578 14578 (0.5 s; others 0 in 1) |  |
| `json-read-wide` | 20,638 | 15,524 | -5,114 | -24.780% | 20638 20638 20638 (0.7 s; others 0 in 1) | 15524 15524 15524 (0.6 s; others 0 in 1) |  |
| `json-write` | 10,904 | 10,693 | -211 | -1.935% | 10904 10904 10904 (0.6 s; others 0 in 1) | 10693 10693 10693 (0.6 s; others 0 in 1) |  |
| `json-write-origin` | 13,461 | 13,108 | -353 | -2.622% | 13461 13461 13461 (0.6 s; others 0 in 1) | 13108 13108 13108 (0.5 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,008 | 18,316 | -692 | -3.641% | 19008 19008 19008 (0.6 s; others 0 in 1) | 18316 18316 18316 (0.6 s; others 0 in 1) |  |
| `json-write-cookie` | 11,564 | 11,034 | -530 | -4.583% | 11564 11564 11564 (0.6 s; others 0 in 1) | 11033 11034 11034 (0.5 s; others 0 in 1) |  |
| `json-write-api-key` | 17,516 | 17,540 | +24 | +0.137% | 17517 17516 17516 (0.7 s; others 0 in 1) | 17541 17540 17540 (0.5 s; others 0 in 1) |  |
| `json-write-browser` | 25,109 | 25,129 | +20 | +0.080% | 25109 25109 25109 (0.7 s; others 0 in 1) | 25129 25129 25129 (0.5 s; others 0 in 1) |  |
| `json-value` | 417,583 | 417,332 | -251 | -0.060% | 417584 417583 417583 (1.7 s; others 255 in 1) | 417332 417334 417332 (1.7 s; others 236 in 1) |  |
| `post-fields` | 17,294 | 17,319 | +25 | +0.145% | 17294 17294 17294 (0.6 s; others 0 in 1) | 17319 17319 17319 (0.6 s; others 0 in 1) |  |
| `post-api-key` | 17,550 | 17,567 | +17 | +0.097% | 17550 17550 17550 (0.5 s; others 0 in 1) | 17567 17567 17567 (0.6 s; others 0 in 1) |  |
| `post-coding` | 17,148 | 17,168 | +20 | +0.117% | 17148 17148 17148 (0.7 s; others 0 in 1) | 17168 17168 17168 (0.6 s; others 0 in 1) |  |
| `cookie-path` | 18,032 | 18,054 | +22 | +0.122% | 18032 18032 18032 (0.5 s; others 0 in 1) | 18054 18053 18054 (0.7 s; others 0 in 1) |  |
| `redirect-target` | 19,977 | 19,993 | +16 | +0.080% | 19977 19977 19977 (0.6 s; others 0 in 1) | 19993 19993 19993 (0.7 s; others 0 in 1) |  |
| `rebuilt-json` | 15,075 | 15,090 | +15 | +0.100% | 15075 15075 15075 (0.7 s; others 0 in 1) | 15091 15090 15090 (0.6 s; others 0 in 1) |  |
| `static-get` | 19,842 | 19,852 | +10 | +0.050% | 19842 19842 19842 (0.6 s; others 0 in 1) | 19852 19852 19852 (0.7 s; others 0 in 1) |  |
| `static-range` | 21,108 | 21,116 | +8 | +0.038% | 21110 21108 21108 (0.6 s; others 0 in 1) | 21115 21116 21116 (0.7 s; others 0 in 1) |  |
| `static-match-range` | 22,522 | 22,524 | +2 | +0.009% | 22522 22522 22522 (0.6 s; others 0 in 1) | 22524 22524 22523 (0.6 s; others 0 in 1) |  |
| `static-stale-range` | 22,546 | 22,548 | +2 | +0.009% | 22546 22543 22546 (0.5 s; others 0 in 1) | 22548 22548 22548 (0.7 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,701 | 22,702 | +1 | +0.004% | 22701 22701 22701 (0.7 s; others 0 in 1) | 22702 22702 22703 (0.7 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,264 | 23,265 | +1 | +0.004% | 23264 23264 23264 (0.6 s; others 0 in 1) | 23265 23265 23265 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 18,423 | 18,430 | +7 | +0.038% | 18423 18423 18423 (0.6 s; others 0 in 1) | 18430 18430 18429 (0.6 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,057 | 19,064 | +7 | +0.037% | 19057 19057 19057 (0.6 s; others 0 in 1) | 19064 19064 19064 (0.6 s; others 0 in 1) |  |
| `static-304-zstd` | 20,199 | 20,211 | +12 | +0.059% | 20202 20199 20199 (0.6 s; others 0 in 1) | 20211 20211 20211 (0.5 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,224 | 22,233 | +9 | +0.040% | 22224 22224 22225 (0.5 s; others 0 in 1) | 22233 22233 22233 (0.6 s; others 0 in 1) |  |
| `screen-json` | 18,725 | 18,736 | +11 | +0.059% | 18725 18725 18725 (0.6 s; others 0 in 1) | 18737 18736 18736 (0.6 s; others 0 in 1) |  |
| `post-chunked` | 20,134 | 19,296 | -838 | -4.162% | 20134 20134 20134 (0.6 s; others 0 in 1) | 19296 19296 19295 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,934 | 46,103 | -831 | -1.771% | 46934 46934 46934 (0.8 s; others 0 in 1) | 46103 46103 46103 (0.8 s; others 0 in 1) |  |
| `get-10` | 15,106 | 15,139 | +33 | +0.218% | 15106 15106 15106 (0.7 s; others 0 in 1) | 15139 15139 15139 (0.6 s; others 0 in 1) |  |
| `options-star` | 15,068 | 15,083 | +15 | +0.100% | 15068 15068 15068 (0.7 s; others 0 in 1) | 15083 15083 15083 (0.7 s; others 0 in 1) |  |
| `connect-tunnel` | 20,510 | 20,430 | -80 | -0.390% | 20510 20503 20516 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20380046 + 130301; 240/1000, 20372837 + 130291; 240/1000, 20385527 + 130301; 240/1000) | 20449 20430 20430 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20318556 + 130301; 240/1000, 20299684 + 130291; 240/1000, 20299678 + 130292; 240/1000) |  |
| `connect-portless` | 20,671 | 20,588 | -83 | -0.402% | 20690 20671 20664 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20559980 + 130291; 240/1000, 20540383 + 130291; 240/1000, 20534104 + 130291; 240/1000) | 20608 20583 20588 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20477961 + 130301; 240/1000, 20452763 + 130301; 240/1000, 20457562 + 130291; 240/1000) |  |
| `empty-leading-lines` | 14,647 | 14,670 | +23 | +0.157% | 14653 14642 14647 (4.1 s; others 137653 in 1; serving + others per window; warm/count watch frees: 14522043 + 130752; 240/1000, 14511032 + 130735; 240/1000, 14509210 + 137653; 240/1000) | 14673 14670 14665 (4.0 s; others 137652 in 1; serving + others per window; warm/count watch frees: 14542677 + 130794; 240/1000, 14539694 + 129899; 240/1000, 14527101 + 137652; 240/1000) |  |
| `long-method-head` | 22,345 | 22,358 | +13 | +0.058% | 22345 22374 22335 (4.2 s; others 129977 in 1; serving + others per window; warm/count watch frees: 22215325 + 129977; 240/1000, 22244446 + 129676; 240/1000, 22206662 + 128256; 240/1000) | 22358 22363 22350 (4.0 s; others 128323 in 1; serving + others per window; warm/count watch frees: 22229770 + 128059; 240/1000, 22234656 + 128323; 240/1000, 22221552 + 128198; 240/1000) |  |
| `short-method-head` | 15,396 | 15,417 | +21 | +0.136% | 15396 15398 15388 (4.1 s; others 129922 in 1; serving + others per window; warm/count watch frees: 15267707 + 128114; 240/1000, 15267797 + 129878; 240/1000, 15257831 + 129922; 240/1000) | 15417 15431 15396 (4.1 s; others 129933 in 1; serving + others per window; warm/count watch frees: 15286751 + 129933; 240/1000, 15302545 + 128145; 240/1000, 15268131 + 128200; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,645 | 44,727 | +82 | +0.184% | 44652 44622 44645 (5.0 s; others 153170 in 1; serving + others per window; warm/count watch frees: 44499403 + 153040; 240/1000, 44468983 + 153055; 240/1000, 44492053 + 153170; 240/1000) | 44731 44719 44727 (5.1 s; others 153355 in 1; serving + others per window; warm/count watch frees: 44578260 + 153098; 240/1000, 44566320 + 153113; 240/1000, 44573166 + 153355; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,639 | 44,728 | +89 | +0.199% | 44658 44637 44639 (5.0 s; others 153115 in 1; serving + others per window; warm/count watch frees: 44505122 + 153076; 240/1000, 44483795 + 153115; 240/1000, 44487471 + 151410; 240/1000) | 44728 44757 44727 (5.1 s; others 153134 in 1; serving + others per window; warm/count watch frees: 44575800 + 152454; 240/1000, 44604155 + 153059; 240/1000, 44573419 + 153134; 240/1000) |  |
| `many-request-fields` | 32,445 | 32,461 | +16 | +0.049% | 32460 32444 32445 (4.0 s; others 130849 in 1; serving + others per window; warm/count watch frees: 32329535 + 130739; 240/1000, 32313270 + 130849; 240/1000, 32314371 + 130790; 240/1000) | 32473 32457 32461 (4.1 s; others 130734 in 1; serving + others per window; warm/count watch frees: 32341900 + 130734; 240/1000, 32326411 + 130679; 240/1000, 32330497 + 130733; 240/1000) |  |
| `unstaged-any-long-split` | 31,417 | 31,457 | +40 | +0.127% | 31417 31417 31417 (3.9 s; others 1020 in 1) | 31457 31457 31456 (3.7 s; others 1020 in 1) |  |
| `close` | 23,126 | 23,082 | -44 | -0.190% | 23131 23126 23122 (2.0 s; others 128629 in 1; serving + others per window; warm/count watch frees: 23002796 + 128628; 240/1000, 22997082 + 128619; 240/1000, 22993294 + 128629; 240/1000) | 23171 23082 23041 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 23040311 + 130345; 240/1000, 22951932 + 130345; 240/1000, 22910766 + 130334; 240/1000) |  |
| `switch` | 37,193 | 37,160 | -33 | -0.089% | 37228 37193 37189 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37091592 + 136459; 240/1000, 37056060 + 136449; 240/1000, 37052165 + 136449; 240/1000) | 37185 37160 37156 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37048957 + 136459; 240/1000, 37023648 + 136459; 240/1000, 37019692 + 136449; 240/1000) |  |
| `get-log` | 15,202 | 15,218 | +16 | +0.105% | 15202 15202 15202 (0.6 s; others 0 in 1) | 15218 15218 15219 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,061 | 13,082 | +21 | +0.161% | 13061 13061 13061 (0.6 s; others 0 in 1) | 13082 13082 13082 (0.6 s; others 0 in 1) |  |
| `post-own` | 10,966 | 10,358 | -608 | -5.544% | 10966 10966 10966 (0.6 s; others 0 in 1) | 10358 10358 10358 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,930 | 9,953 | +23 | +0.232% | 9930 9930 9931 (0.6 s; others 0 in 1) | 9953 9953 9953 (0.7 s; others 0 in 1) |  |
| `pipeline-own` | 8,649 | 8,671 | +22 | +0.254% | 8650 8649 8649 (0.6 s; others 0 in 1) | 8671 8671 8671 (0.6 s; others 0 in 1) |  |
| `get-browser-own` | 19,595 | 19,617 | +22 | +0.112% | 19594 19595 19595 (0.7 s; others 0 in 1) | 19617 19616 19617 (0.7 s; others 0 in 1) |  |
| `page-browser-own` | 205,841 | 205,803 | -38 | -0.018% | 205840 205841 205841 (0.9 s; others 0 in 1) | 205802 205803 205803 (1.0 s; others 255 in 1) |  |
| `unstaged-any-long-own` | 22,945 | 22,970 | +25 | +0.109% | 22945 22945 22945 (0.6 s; others 0 in 1) | 22969 22970 22970 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,417 | 31,457 | +40 | +0.127% | 31417 31417 31417 (3.8 s; others 1020 in 1) | 31457 31456 31457 (3.7 s; others 1020 in 1) |  |
| `post-chunked-own` | 20,133 | 19,296 | -837 | -4.157% | 20133 20133 20134 (0.6 s; others 0 in 1) | 19296 19296 19296 (0.5 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,934 | 46,103 | -831 | -1.771% | 46934 46934 46934 (0.6 s; others 0 in 1) | 46103 46103 46103 (0.7 s; others 0 in 1) |  |
| `close-own` | 23,127 | 23,043 | -84 | -0.363% | 23145 23120 23127 (2.0 s; others 128619 in 1; serving + others per window; warm/count watch frees: 23016320 + 128618; 240/1000, 22991617 + 128619; 240/1000, 22998697 + 128619; 240/1000) | 23062 23043 23033 (2.0 s; others 130336 in 1; serving + others per window; warm/count watch frees: 22932120 + 130335; 240/1000, 22912477 + 130336; 240/1000, 22902978 + 130334; 240/1000) |  |
| `switch-own` | 37,216 | 37,171 | -45 | -0.121% | 37216 37198 37216 (2.1 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37079589 + 136449; 240/1000, 37061642 + 136459; 240/1000, 37079915 + 136459; 240/1000) | 37176 37171 37160 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37039319 + 136449; 240/1000, 37034677 + 136458; 240/1000, 37023657 + 136459; 240/1000) |  |
| `get-10-own` | 15,107 | 15,139 | +32 | +0.212% | 15107 15107 15107 (0.5 s; others 0 in 1) | 15139 15139 15139 (0.7 s; others 0 in 1) |  |
| `options-star-own` | 15,068 | 15,083 | +15 | +0.100% | 15068 15068 15068 (0.5 s; others 0 in 1) | 15083 15083 15083 (0.7 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,501 | 20,423 | -78 | -0.380% | 20508 20501 20501 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20377775 + 130301; 240/1000, 20370518 + 130291; 240/1000, 20370539 + 130291; 240/1000) | 20433 20421 20423 (2.0 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20302854 + 130291; 240/1000, 20290232 + 130291; 240/1000, 20292501 + 130292; 240/1000) |  |
| `connect-portless-own` | 20,680 | 20,582 | -98 | -0.474% | 20684 20680 20674 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20553723 + 130290; 240/1000, 20549607 + 130291; 240/1000, 20544170 + 130291; 240/1000) | 20610 20582 20582 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20479669 + 130291; 240/1000, 20452189 + 130301; 240/1000, 20451306 + 130301; 240/1000) |  |
| `empty-leading-lines-own` | 14,656 | 14,661 | +5 | +0.034% | 14658 14656 14636 (3.9 s; others 130882 in 1; serving + others per window; warm/count watch frees: 14527322 + 130756; 240/1000, 14524777 + 130882; 240/1000, 14505237 + 130679; 240/1000) | 14668 14656 14661 (4.1 s; others 130738 in 1; serving + others per window; warm/count watch frees: 14536915 + 130738; 240/1000, 14524952 + 130678; 240/1000, 14530343 + 130734; 240/1000) |  |
| `long-method-head-own` | 22,336 | 22,347 | +11 | +0.049% | 22336 22336 22341 (4.0 s; others 128268 in 1; serving + others per window; warm/count watch frees: 22207911 + 128169; 240/1000, 22208026 + 128200; 240/1000, 22212897 + 128268; 240/1000) | 22364 22347 22345 (4.1 s; others 129977 in 1; serving + others per window; warm/count watch frees: 22236025 + 128224; 240/1000, 22217293 + 129977; 240/1000, 22215073 + 129731; 240/1000) |  |
| `short-method-head-own` | 15,389 | 15,399 | +10 | +0.065% | 15407 15389 15387 (4.1 s; others 129731 in 1; serving + others per window; warm/count watch frees: 15278925 + 128254; 240/1000, 15259244 + 129731; 240/1000, 15257809 + 129676; 240/1000) | 15415 15393 15399 (4.1 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15287062 + 128254; 240/1000, 15265233 + 128144; 240/1000, 15271075 + 128199; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,661 | 44,742 | +81 | +0.181% | 44674 44661 44644 (5.1 s; others 153393 in 1; serving + others per window; warm/count watch frees: 44520998 + 153240; 240/1000, 44507746 + 153393; 240/1000, 44490412 + 153259; 240/1000) | 44744 44732 44742 (5.0 s; others 153189 in 1; serving + others per window; warm/count watch frees: 44592419 + 151481; 240/1000, 44578990 + 153115; 240/1000, 44589183 + 153189; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,660 | 44,725 | +65 | +0.146% | 44667 44660 44649 (5.1 s; others 153319 in 1; serving + others per window; warm/count watch frees: 44513840 + 153114; 240/1000, 44507179 + 153319; 240/1000, 44495861 + 153134; 240/1000) | 44731 44711 44725 (5.2 s; others 153331 in 1; serving + others per window; warm/count watch frees: 44577719 + 153094; 240/1000, 44557424 + 153331; 240/1000, 44571923 + 153036; 240/1000) |  |
| `many-request-fields-own` | 32,454 | 32,467 | +13 | +0.040% | 32460 32450 32454 (4.2 s; others 137858 in 1; serving + others per window; warm/count watch frees: 32329192 + 130743; 240/1000, 32312125 + 137858; 240/1000, 32318432 + 135835; 240/1000) | 32467 32465 32467 (4.1 s; others 130743 in 1; serving + others per window; warm/count watch frees: 32335847 + 130680; 240/1000, 32334566 + 130743; 240/1000, 32335808 + 130733; 240/1000) |  |
| `json-compressed-own` | 102,142 | 101,639 | -503 | -0.492% | 102142 102142 102143 (0.7 s; others 0 in 1) | 101640 101639 101639 (0.9 s; others 0 in 1) |  |
| `get-handed-own` | 13,061 | 13,082 | +21 | +0.161% | 13061 13061 13061 (0.7 s; others 0 in 1) | 13082 13082 13082 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,309 | 17,337 | +28 | +0.162% | 17309 17309 17309 (0.5 s; others 0 in 1) | 17337 17337 17337 (0.7 s; others 0 in 1) |  |
| `reset-own` | 23,491 | 23,522 | +31 | +0.132% | 23496 23491 23461 (3.1 s; others 152939 in 1; serving + others per window; warm/count watch frees: 23343219 + 152689; 240/1000, 23337649 + 152903; 240/1000, 23308487 + 152939; 240/1000) | 23537 23513 23522 (3.0 s; others 152903 in 1; serving + others per window; warm/count watch frees: 23384395 + 152111; 240/1000, 23359685 + 152903; 240/1000, 23370259 + 151304; 240/1000) |  |
| `unsendable-head-own` | 16,657 | 16,669 | +12 | +0.072% | 16661 16644 16657 (2.0 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16530999 + 130413; 240/1000, 16513668 + 130209; 240/1000, 16526270 + 130412; 240/1000) | 16692 16669 16668 (1.9 s; others 130423 in 1; serving + others per window; warm/count watch frees: 16561286 + 130423; 240/1000, 16539071 + 130423; 240/1000, 16537632 + 130210; 240/1000) |  |
| `quiet-timeout-own` | 29,424 | 29,448 | +24 | +0.082% | 29435 29420 29424 (7.1 s; others 308852 in 1; serving + others per window; warm/count watch frees: 29128647 + 306316; 240/1000, 29111333 + 308852; 240/1000, 29116352 + 307201; 240/1000) | 29459 29436 29448 (7.2 s; others 307862 in 1; serving + others per window; warm/count watch frees: 29151863 + 307075; 240/1000, 29127908 + 307862; 240/1000, 29141930 + 306418; 240/1000) |  |
| `quiet-timeout-10-own` | 26,155 | 26,204 | +49 | +0.187% | 26171 26155 26153 (7.2 s; others 308889 in 1; serving + others per window; warm/count watch frees: 25862833 + 308084; 240/1000, 25849343 + 305956; 240/1000, 25844266 + 308889; 240/1000) | 26219 26204 26202 (7.2 s; others 309759 in 1; serving + others per window; warm/count watch frees: 25911403 + 307575; 240/1000, 25893813 + 309759; 240/1000, 25894359 + 307331; 240/1000) |  |
| `idle-feed-own` | 33,903 | 33,928 | +25 | +0.074% | 33903 33902 33905 (3.4 s; others 136810 in 1; serving + others per window; warm/count watch frees: 33766665 + 136810; 240/1000, 33765624 + 136792; 240/1000, 33769504 + 135035; 240/1000) | 33929 33928 33928 (3.3 s; others 135885 in 1; serving + others per window; warm/count watch frees: 33792700 + 135885; 240/1000, 33792029 + 135880; 240/1000, 33792545 + 135879; 240/1000) |  |
| `half-close-reply-own` | 28,817 | 28,841 | +24 | +0.083% | 28828 28817 28810 (2.0 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28697355 + 130344; 240/1000, 28686559 + 130334; 240/1000, 28679824 + 130334; 240/1000) | 28858 28841 28823 (2.0 s; others 130345 in 1; serving + others per window; warm/count watch frees: 28727575 + 130344; 240/1000, 28710918 + 130345; 240/1000, 28692397 + 130335; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,093 | 26,120 | +27 | +0.103% | 26093 26093 26092 (task only; thread totals for context; 9.5 s; others 390724 in 1; serving + others per window; warm/count watch frees: 38592484 + 390724; 240/1000, 38694410 + 388716; 240/1000, 38513283 + 387197; 240/1000) | 26119 26120 26120 (task only; thread totals for context; 9.4 s; others 387825 in 1; serving + others per window; warm/count watch frees: 38636450 + 387585; 240/1000, 38679094 + 387825; 240/1000, 38542029 + 386613; 240/1000) |  |
| `closing-drain-own` | 26,059 | 25,974 | -85 | -0.326% | 26096 26059 25923 (2.0 s; others 136411 in 1; serving + others per window; warm/count watch frees: 25967197 + 128629; 240/1000, 25923010 + 136409; 240/1000, 25786482 + 136411; 240/1000) | 26048 25935 25974 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 25917565 + 130345; 240/1000, 25805143 + 130345; 240/1000, 25843666 + 130345; 240/1000) |  |
| `body-reset-own` | 42,942 | 42,968 | +26 | +0.061% | 42942 42942 42942 (5.4 s; others 126327 in 1; serving + others per window; warm/count watch frees: 42815795 + 126327; 240/1000, 42815499 + 126270; 240/1000, 42815815 + 126289; 240/1000) | 42968 42968 42968 (5.3 s; others 126367 in 1; serving + others per window; warm/count watch frees: 42841537 + 126270; 240/1000, 42841830 + 126196; 240/1000, 42841952 + 126367; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,158 | 125,497 | +339 | +0.271% | 125214 125158 125154 (2.3 s; others 152795 in 1; serving + others per window; warm/count watch frees: 125061983 + 151690; 240/1000, 125006602 + 151043; 240/1000, 125000820 + 152795; 240/1000) | 125549 125497 125478 (2.3 s; others 152797 in 1; serving + others per window; warm/count watch frees: 125396355 + 152752; 240/1000, 125344602 + 152752; 240/1000, 125325680 + 152797; 240/1000) |  |
| `text-planned` | 8,807 | 8,699 | -108 | -1.226% | 8807 8807 8807 (0.6 s; others 0 in 1) | 8699 8699 8699 (0.7 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,468 | 9,033 | -435 | -4.594% | 9468 9468 9468 (0.5 s; others 0 in 1) | 9033 9033 9033 (0.5 s; others 0 in 1) |  |
| `words-deadline` | 10,506 | 10,397 | -109 | -1.038% | 10505 10506 10506 (0.6 s; others 0 in 1) | 10397 10397 10397 (0.6 s; others 0 in 1) |  |
| `words-compression` | 9,603 | 9,119 | -484 | -5.040% | 9603 9603 9603 (0.5 s; others 0 in 1) | 9119 9119 9119 (0.7 s; others 0 in 1) |  |
| `words-origins` | 8,808 | 8,699 | -109 | -1.238% | 8808 8808 8808 (0.6 s; others 0 in 1) | 8699 8699 8699 (0.6 s; others 0 in 1) |  |
| `words-error-pages` | 13,881 | 13,897 | +16 | +0.115% | 13881 13881 13881 (0.7 s; others 0 in 1) | 13897 13897 13897 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,218 | 6,238 | +20 | +0.322% | 6218 6218 6218 (0.5 s; others 0 in 1) | 6238 6238 6238 (0.7 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,631 | 10,650 | +19 | +0.179% | 10631 10631 10631 (0.6 s; others 0 in 1) | 10650 10650 10650 (0.7 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,501 | 7,520 | +19 | +0.253% | 7500 7501 7501 (0.6 s; others 0 in 1) | 7520 7520 7520 (0.7 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,707 | 11,720 | +13 | +0.111% | 11707 11707 11707 (0.6 s; others 0 in 1) | 11720 11720 11721 (0.6 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,218 | 6,238 | +20 | +0.322% | 6218 6218 6218 (0.6 s; others 0 in 1) | 6238 6238 6238 (0.7 s; others 0 in 1) |  |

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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,141,888) | 30,698,400 (31,141,888) 30,698,400 (31,137,792) 30,698,400 (31,145,984) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,201,024) 34,698,400 (35,192,832) | 34,698,400 (35,196,928) 34,698,400 (35,192,832) 34,698,400 (35,196,928) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,806,400) 21,347,168 (8,822,784) 21,347,168 (8,826,880) | 21,347,168 (8,830,976) 21,347,168 (8,830,976) 21,347,168 (8,822,784) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,141,888) 30,698,400 (31,133,696) 30,698,400 (31,141,888) | 30,698,400 (31,141,888) 30,698,400 (31,137,792) 30,698,400 (31,137,792) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,201,024) 34,698,400 (35,205,120) | 34,698,400 (35,201,024) 34,698,400 (35,196,928) 34,698,400 (35,196,928) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,347,168 (8,818,688) 21,347,168 (8,818,688) | 21,347,168 (8,826,880) 21,347,168 (8,818,688) 21,355,360 (8,798,208) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10485760 before, 41623552 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10665984 before, 41807872 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10330112 before, 41472000 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10309632 before, 41451520 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10715136 before, 41852928 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10575872 before, 41721856 after, 31145984 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10186752 before, 45383680 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10448896 before, 45649920 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10637312 before, 45830144 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10543104 before, 45740032 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10444800 before, 45637632 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10600448 before, 45797376 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1761 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10387456 before, 19193856 after, 8806400 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10301440 before, 19124224 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10657792 before, 19484672 after, 8826880 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1766 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10272768 before, 19103744 after, 8830976 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1766 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10473472 before, 19304448 after, 8830976 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10645504 before, 19468288 after, 8822784 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10629120 before, 41771008 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10219520 before, 41353216 after, 31133696 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10498048 before, 41639936 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10465280 before, 41607168 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10530816 before, 41668608 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10661888 before, 41799680 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10448896 before, 45645824 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10522624 before, 45723648 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7041 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10252288 before, 45457408 after, 35205120 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10579968 before, 45780992 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10530816 before, 45727744 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10539008 before, 45735936 after, 35196928 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10424320 before, 19247104 after, 8822784 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10338304 before, 19156992 after, 8818688 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10424320 before, 19243008 after, 8818688 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10444800 before, 19271680 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10436608 before, 19255296 after, 8818688 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21355360 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10301440 before, 19099648 after, 8798208 grown, in 4096-byte pages)
```
