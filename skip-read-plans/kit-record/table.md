## What a request costs: `15fcbd416` against `2f2f139a9`

**Passes as counted.** No case's instruction count rises by more than +0.5% of base's, no case's allocations rise, idle memory does not rise, and both builds gave every case its answer. Read from the description: `Request path: counted`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,061 | 12,897 | -164 | -1.256% | 13061 13061 13061 (0.7 s; others 0 in 1) | 12897 12897 12897 (0.6 s; others 0 in 1) |  |
| `post` | 10,967 | 10,803 | -164 | -1.495% | 10967 10967 10967 (0.7 s; others 0 in 1) | 10803 10803 10803 (0.6 s; others 0 in 1) |  |
| `post-absolute` | 13,779 | 13,614 | -165 | -1.197% | 13779 13779 13779 (0.7 s; others 0 in 1) | 13614 13614 13614 (0.6 s; others 0 in 1) |  |
| `unstaged` | 9,930 | 9,766 | -164 | -1.652% | 9930 9930 9930 (0.6 s; others 0 in 1) | 9766 9766 9766 (0.6 s; others 0 in 1) |  |
| `pipeline` | 8,649 | 8,486 | -163 | -1.885% | 8649 8649 8649 (0.7 s; others 0 in 1) | 8486 8486 8486 (0.7 s; others 0 in 1) |  |
| `text` | 14,137 | 13,973 | -164 | -1.160% | 14137 14137 14137 (0.6 s; others 0 in 1) | 13973 13973 13973 (0.6 s; others 0 in 1) |  |
| `page` | 27,339 | 27,175 | -164 | -0.600% | 27339 27339 27339 (0.6 s; others 0 in 1) | 27175 27175 27174 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,513 | 19,349 | -164 | -0.840% | 19513 19513 19513 (0.7 s; others 0 in 1) | 19349 19349 19349 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,020 | 31,857 | -163 | -0.509% | 32020 32020 32020 (0.7 s; others 0 in 1) | 31857 31857 31857 (0.8 s; others 0 in 1) |  |
| `prefill-f32` | 19,210 | 19,046 | -164 | -0.854% | 19210 19210 19210 (0.6 s; others 0 in 1) | 19046 19046 19046 (0.7 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,250 | 19,086 | -164 | -0.852% | 19250 19250 19250 (0.7 s; others 0 in 1) | 19086 19086 19086 (0.7 s; others 0 in 1) |  |
| `prefill-f64` | 20,073 | 19,909 | -164 | -0.817% | 20073 20073 20073 (0.7 s; others 0 in 1) | 19909 19909 19909 (0.7 s; others 0 in 1) |  |
| `get-browser` | 19,594 | 19,430 | -164 | -0.837% | 19594 19594 19594 (0.7 s; others 0 in 1) | 19430 19430 19430 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,202 | 22,038 | -164 | -0.739% | 22202 22202 22202 (0.6 s; others 0 in 1) | 22038 22038 22038 (0.6 s; others 0 in 1) |  |
| `page-browser` | 205,808 | 205,645 | -163 | -0.079% | 205808 205809 205808 (1.0 s; others 255 in 1) | 205645 205645 205644 (0.9 s; others 0 in 1) |  |
| `get-any` | 12,977 | 12,813 | -164 | -1.264% | 12977 12977 12977 (0.6 s; others 0 in 1) | 12813 12813 12813 (0.7 s; others 0 in 1) |  |
| `unstaged-any` | 9,846 | 9,682 | -164 | -1.666% | 9846 9846 9846 (0.7 s; others 0 in 1) | 9682 9682 9682 (0.7 s; others 0 in 1) |  |
| `get-any-last` | 19,767 | 19,603 | -164 | -0.830% | 19767 19767 19767 (0.7 s; others 0 in 1) | 19603 19603 19603 (0.6 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,397 | 15,233 | -164 | -1.065% | 15397 15397 15397 (0.7 s; others 0 in 1) | 15233 15233 15233 (0.6 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,991 | 9,827 | -164 | -1.641% | 9991 9992 9991 (0.6 s; others 0 in 1) | 9827 9828 9827 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,945 | 22,781 | -164 | -0.715% | 22945 22945 22945 (0.7 s; others 0 in 1) | 22781 22781 22781 (0.7 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,089 | 22,925 | -164 | -0.710% | 23089 23089 23089 (0.7 s; others 0 in 1) | 22925 22925 22925 (0.6 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,854 | 9,690 | -164 | -1.664% | 9854 9854 9854 (0.7 s; others 0 in 1) | 9690 9690 9690 (0.6 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,993 | 9,829 | -164 | -1.641% | 9993 9993 9993 (0.7 s; others 0 in 1) | 9829 9829 9829 (0.7 s; others 0 in 1) |  |
| `unstaged-fields` | 12,035 | 11,871 | -164 | -1.363% | 12035 12035 12035 (0.7 s; others 0 in 1) | 11871 11871 11871 (0.7 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,307 | 9,143 | -164 | -1.762% | 9307 9307 9307 (0.6 s; others 0 in 1) | 9143 9143 9143 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,027 | 7,862 | -165 | -2.056% | 8027 8027 8026 (0.7 s; others 0 in 1) | 7862 7862 7862 (0.6 s; others 0 in 1) |  |
| `media` | 14,030 | 13,866 | -164 | -1.169% | 14030 14030 14030 (0.7 s; others 0 in 1) | 13866 13866 13866 (0.6 s; others 0 in 1) |  |
| `media-stream` | 16,353 | 16,189 | -164 | -1.003% | 16353 16353 16353 (0.5 s; others 0 in 1) | 16189 16189 16189 (0.7 s; others 0 in 1) |  |
| `json` | 14,393 | 14,230 | -163 | -1.132% | 14393 14393 14394 (0.6 s; others 0 in 1) | 14230 14230 14230 (0.6 s; others 0 in 1) |  |
| `json-prose` | 20,673 | 20,509 | -164 | -0.793% | 20673 20673 20673 (0.6 s; others 0 in 1) | 20509 20509 20509 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 8,379 | 8,215 | -164 | -1.957% | 8379 8379 8379 (0.7 s; others 0 in 1) | 8215 8215 8215 (0.7 s; others 0 in 1) |  |
| `json-read-curl` | 9,873 | 9,709 | -164 | -1.661% | 9873 9873 9873 (0.7 s; others 0 in 1) | 9709 9709 9709 (0.6 s; others 0 in 1) |  |
| `json-read-nginx` | 11,043 | 10,880 | -163 | -1.476% | 11043 11043 11044 (0.6 s; others 0 in 1) | 10879 10880 10880 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 13,251 | 13,088 | -163 | -1.230% | 13251 13251 13251 (0.7 s; others 0 in 1) | 13088 13088 13088 (0.7 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,231 | 14,066 | -165 | -1.159% | 14231 14231 14230 (0.6 s; others 0 in 1) | 14066 14066 14066 (0.7 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,588 | 18,424 | -164 | -0.882% | 18588 18588 18588 (0.7 s; others 0 in 1) | 18425 18424 18424 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 16,268 | 16,104 | -164 | -1.008% | 16268 16268 16268 (0.6 s; others 0 in 1) | 16104 16104 16104 (0.6 s; others 0 in 1) |  |
| `json-read-corten` | 16,316 | 16,152 | -164 | -1.005% | 16316 16316 16316 (0.6 s; others 0 in 1) | 16152 16152 16152 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 15,844 | 15,680 | -164 | -1.035% | 15844 15844 15844 (0.7 s; others 0 in 1) | 15680 15680 15680 (0.7 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 16,898 | 16,735 | -163 | -0.965% | 16898 16898 16898 (0.6 s; others 0 in 1) | 16734 16735 16735 (0.6 s; others 0 in 1) |  |
| `json-read-api-key` | 14,553 | 14,389 | -164 | -1.127% | 14553 14553 14553 (0.6 s; others 0 in 1) | 14389 14389 14389 (0.7 s; others 0 in 1) |  |
| `json-read-wide` | 20,638 | 20,473 | -165 | -0.799% | 20638 20638 20638 (0.7 s; others 0 in 1) | 20474 20473 20473 (0.7 s; others 0 in 1) |  |
| `json-write` | 10,904 | 10,740 | -164 | -1.504% | 10904 10904 10904 (0.6 s; others 0 in 1) | 10740 10740 10740 (0.6 s; others 0 in 1) |  |
| `json-write-origin` | 13,461 | 13,296 | -165 | -1.226% | 13461 13461 13460 (0.6 s; others 0 in 1) | 13296 13296 13296 (0.7 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,008 | 18,845 | -163 | -0.858% | 19008 19008 19008 (0.7 s; others 0 in 1) | 18844 18845 18845 (0.7 s; others 0 in 1) |  |
| `json-write-cookie` | 11,565 | 11,401 | -164 | -1.418% | 11565 11565 11565 (0.7 s; others 0 in 1) | 11401 11401 11401 (0.6 s; others 0 in 1) |  |
| `json-write-api-key` | 17,517 | 17,353 | -164 | -0.936% | 17517 17517 17517 (0.6 s; others 0 in 1) | 17353 17352 17353 (0.7 s; others 0 in 1) |  |
| `json-write-browser` | 25,114 | 24,945 | -169 | -0.673% | 25114 25114 25113 (0.5 s; others 0 in 1) | 24945 24945 24945 (0.6 s; others 0 in 1) |  |
| `json-value` | 417,583 | 417,419 | -164 | -0.039% | 417583 417584 417583 (1.6 s; others 236 in 1) | 417419 417419 417419 (1.7 s; others 236 in 1) |  |
| `post-fields` | 17,294 | 17,130 | -164 | -0.948% | 17294 17294 17294 (0.7 s; others 0 in 1) | 17130 17130 17130 (0.6 s; others 0 in 1) |  |
| `post-api-key` | 17,550 | 17,386 | -164 | -0.934% | 17550 17550 17550 (0.7 s; others 0 in 1) | 17386 17386 17386 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,148 | 16,984 | -164 | -0.956% | 17148 17148 17148 (0.6 s; others 0 in 1) | 16984 16984 16984 (0.6 s; others 0 in 1) |  |
| `cookie-path` | 18,032 | 17,868 | -164 | -0.909% | 18032 18032 18032 (0.7 s; others 0 in 1) | 17868 17868 17868 (0.7 s; others 0 in 1) |  |
| `redirect-target` | 19,977 | 19,813 | -164 | -0.821% | 19977 19977 19977 (0.7 s; others 0 in 1) | 19813 19813 19813 (0.7 s; others 0 in 1) |  |
| `rebuilt-json` | 15,075 | 14,911 | -164 | -1.088% | 15075 15075 15075 (0.6 s; others 0 in 1) | 14911 14911 14911 (0.7 s; others 0 in 1) |  |
| `static-get` | 19,842 | 19,678 | -164 | -0.827% | 19842 19843 19842 (0.7 s; others 0 in 1) | 19678 19678 19678 (0.7 s; others 0 in 1) |  |
| `static-range` | 21,108 | 20,944 | -164 | -0.777% | 21108 21108 21108 (0.7 s; others 0 in 1) | 20944 20944 20944 (0.7 s; others 0 in 1) |  |
| `static-match-range` | 22,522 | 22,358 | -164 | -0.728% | 22522 22522 22522 (0.7 s; others 0 in 1) | 22358 22358 22358 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,544 | 22,380 | -164 | -0.727% | 22547 22544 22544 (0.7 s; others 0 in 1) | 22382 22379 22380 (0.6 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,701 | 22,537 | -164 | -0.722% | 22701 22701 22701 (0.7 s; others 0 in 1) | 22537 22537 22537 (0.7 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,263 | 23,099 | -164 | -0.705% | 23263 23263 23263 (0.7 s; others 0 in 1) | 23099 23099 23099 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 18,422 | 18,258 | -164 | -0.890% | 18422 18422 18422 (0.6 s; others 0 in 1) | 18258 18258 18259 (0.7 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,036 | 18,875 | -161 | -0.846% | 19036 19036 19039 (0.7 s; others 0 in 1) | 18875 18872 18875 (0.7 s; others 0 in 1) |  |
| `static-304-zstd` | 20,199 | 20,035 | -164 | -0.812% | 20199 20199 20199 (0.7 s; others 0 in 1) | 20035 20035 20035 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,208 | 22,044 | -164 | -0.738% | 22208 22208 22208 (0.7 s; others 0 in 1) | 22044 22044 22044 (0.7 s; others 0 in 1) |  |
| `screen-json` | 18,725 | 18,561 | -164 | -0.876% | 18725 18725 18725 (0.7 s; others 0 in 1) | 18561 18561 18561 (0.6 s; others 0 in 1) |  |
| `post-chunked` | 20,133 | 20,158 | +25 | +0.124% | 20133 20133 20133 (0.6 s; others 0 in 1) | 20158 20158 20158 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,934 | 47,036 | +102 | +0.217% | 46934 46934 46934 (0.7 s; others 0 in 1) | 47036 47036 47036 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,128 | 14,964 | -164 | -1.084% | 15128 15128 15128 (0.7 s; others 0 in 1) | 14964 14964 14964 (0.6 s; others 0 in 1) |  |
| `options-star` | 15,068 | 14,904 | -164 | -1.088% | 15068 15068 15068 (0.7 s; others 0 in 1) | 14904 14904 14904 (0.6 s; others 0 in 1) |  |
| `connect-tunnel` | 20,520 | 20,357 | -163 | -0.794% | 20520 20543 20502 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20389532 + 130291; 240/1000, 20412535 + 130291; 240/1000, 20371392 + 130301; 240/1000) | 20357 20357 20380 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20227128 + 130291; 240/1000, 20226479 + 130291; 240/1000, 20250073 + 130291; 240/1000) |  |
| `connect-portless` | 20,676 | 20,523 | -153 | -0.740% | 20697 20664 20676 (2.0 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20566316 + 130291; 240/1000, 20534085 + 130291; 240/1000, 20545840 + 130291; 240/1000) | 20546 20483 20523 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20415964 + 130290; 240/1000, 20352768 + 130301; 240/1000, 20393186 + 130291; 240/1000) |  |
| `empty-leading-lines` | 14,646 | 14,643 | -3 | -0.020% | 14665 14646 14640 (4.1 s; others 130789 in 1; serving + others per window; warm/count watch frees: 14534541 + 130789; 240/1000, 14514794 + 130734; 240/1000, 14509704 + 130789; 240/1000) | 14660 14643 14638 (4.1 s; others 130794 in 1; serving + others per window; warm/count watch frees: 14529551 + 130794; 240/1000, 14512567 + 130678; 240/1000, 14507484 + 130789; 240/1000) |  |
| `long-method-head` | 22,336 | 22,344 | +8 | +0.036% | 22348 22336 22334 (4.1 s; others 128199 in 1; serving + others per window; warm/count watch frees: 22220096 + 128169; 240/1000, 22208220 + 128145; 240/1000, 22206125 + 128199; 240/1000) | 22357 22344 22334 (4.1 s; others 129731 in 1; serving + others per window; warm/count watch frees: 22229325 + 128059; 240/1000, 22214068 + 129731; 240/1000, 22205845 + 128144; 240/1000) |  |
| `short-method-head` | 15,382 | 15,390 | +8 | +0.052% | 15402 15379 15382 (4.1 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15273686 + 128169; 240/1000, 15250407 + 128254; 240/1000, 15253945 + 128254; 240/1000) | 15403 15385 15390 (4.1 s; others 129786 in 1; serving + others per window; warm/count watch frees: 15274594 + 128114; 240/1000, 15256483 + 128144; 240/1000, 15259971 + 129786; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,619 | 44,668 | +49 | +0.110% | 44619 44652 44613 (5.2 s; others 153357 in 1; serving + others per window; warm/count watch frees: 44465316 + 153332; 240/1000, 44498405 + 153357; 240/1000, 44459378 + 153331; 240/1000) | 44691 44668 44630 (5.0 s; others 153153 in 1; serving + others per window; warm/count watch frees: 44537418 + 153149; 240/1000, 44514672 + 153153; 240/1000, 44476469 + 153091; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,620 | 44,649 | +29 | +0.065% | 44639 44617 44620 (5.1 s; others 153338 in 1; serving + others per window; warm/count watch frees: 44485888 + 153058; 240/1000, 44463486 + 153130; 240/1000, 44466245 + 153338; 240/1000) | 44678 44648 44649 (5.2 s; others 153314 in 1; serving + others per window; warm/count watch frees: 44524192 + 153314; 240/1000, 44494977 + 153283; 240/1000, 44495758 + 153079; 240/1000) |  |
| `many-request-fields` | 32,450 | 32,446 | -4 | -0.012% | 32447 32450 32450 (4.2 s; others 137541 in 1; serving + others per window; warm/count watch frees: 32316092 + 130788; 240/1000, 32319121 + 130788; 240/1000, 32312644 + 137541; 240/1000) | 32448 32446 32440 (4.0 s; others 136843 in 1; serving + others per window; warm/count watch frees: 32317032 + 130737; 240/1000, 32309526 + 136843; 240/1000, 32309081 + 130734; 240/1000) |  |
| `unstaged-any-long-split` | 31,417 | 31,253 | -164 | -0.522% | 31417 31417 31417 (3.9 s; others 1020 in 1) | 31253 31253 31253 (3.8 s; others 1020 in 1) |  |
| `close` | 23,131 | 22,957 | -174 | -0.752% | 23147 23131 23126 (2.1 s; others 136400 in 1; serving + others per window; warm/count watch frees: 23018638 + 128628; 240/1000, 22994268 + 136400; 240/1000, 22997086 + 128619; 240/1000) | 22968 22957 22934 (2.1 s; others 136410 in 1; serving + others per window; warm/count watch frees: 22839793 + 128618; 240/1000, 22820901 + 136410; 240/1000, 22804925 + 128619; 240/1000) |  |
| `switch` | 37,201 | 37,023 | -178 | -0.478% | 37223 37201 37196 (2.1 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37086230 + 136458; 240/1000, 37064854 + 136459; 240/1000, 37059208 + 136449; 240/1000) | 37059 37023 37013 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 36922927 + 136448; 240/1000, 36886586 + 136459; 240/1000, 36876896 + 136449; 240/1000) |  |
| `get-log` | 15,202 | 15,038 | -164 | -1.079% | 15202 15202 15202 (0.7 s; others 0 in 1) | 15039 15038 15038 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,061 | 12,897 | -164 | -1.256% | 13061 13061 13061 (0.6 s; others 0 in 1) | 12897 12897 12897 (0.6 s; others 0 in 1) |  |
| `post-own` | 10,966 | 10,803 | -163 | -1.486% | 10966 10966 10967 (0.5 s; others 0 in 1) | 10803 10803 10803 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,931 | 9,767 | -164 | -1.651% | 9931 9931 9931 (0.7 s; others 0 in 1) | 9767 9766 9767 (0.7 s; others 0 in 1) |  |
| `pipeline-own` | 8,650 | 8,485 | -165 | -1.908% | 8650 8650 8649 (0.7 s; others 0 in 1) | 8486 8485 8485 (0.7 s; others 0 in 1) |  |
| `get-browser-own` | 19,594 | 19,430 | -164 | -0.837% | 19594 19594 19594 (0.7 s; others 0 in 1) | 19430 19431 19430 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 205,809 | 205,645 | -164 | -0.080% | 205809 205808 205809 (0.9 s; others 0 in 1) | 205645 205644 205645 (0.9 s; others 0 in 1) |  |
| `unstaged-any-long-own` | 22,946 | 22,782 | -164 | -0.715% | 22946 22946 22946 (0.6 s; others 0 in 1) | 22782 22782 22782 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,417 | 31,253 | -164 | -0.522% | 31417 31417 31417 (3.9 s; others 1020 in 1) | 31253 31253 31253 (4.0 s; others 1020 in 1) |  |
| `post-chunked-own` | 20,133 | 20,158 | +25 | +0.124% | 20132 20133 20133 (0.7 s; others 0 in 1) | 20158 20158 20158 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,934 | 47,036 | +102 | +0.217% | 46934 46934 46934 (0.8 s; others 0 in 1) | 47036 47036 47036 (0.7 s; others 0 in 1) |  |
| `close-own` | 23,136 | 22,945 | -191 | -0.826% | 23151 23131 23136 (2.0 s; others 136410 in 1; serving + others per window; warm/count watch frees: 23022402 + 128629; 240/1000, 22994235 + 136410; 240/1000, 22999714 + 136400; 240/1000) | 22962 22943 22945 (2.1 s; others 128629 in 1; serving + others per window; warm/count watch frees: 22833508 + 128627; 240/1000, 22814643 + 128629; 240/1000, 22815935 + 128628; 240/1000) |  |
| `switch-own` | 37,198 | 37,018 | -180 | -0.484% | 37223 37195 37198 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37086186 + 136458; 240/1000, 37058554 + 136459; 240/1000, 37061714 + 136449; 240/1000) | 37051 37018 37011 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 36914254 + 136448; 240/1000, 36881107 + 136449; 240/1000, 36874766 + 136459; 240/1000) |  |
| `get-10-own` | 15,128 | 14,963 | -165 | -1.091% | 15128 15127 15128 (0.6 s; others 0 in 1) | 14963 14963 14963 (0.6 s; others 0 in 1) |  |
| `options-star-own` | 15,068 | 14,904 | -164 | -1.088% | 15068 15068 15068 (0.6 s; others 0 in 1) | 14904 14904 14904 (0.6 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,530 | 20,320 | -210 | -1.023% | 20530 20511 20580 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20399695 + 130301; 240/1000, 20380886 + 130301; 240/1000, 20449542 + 130292; 240/1000) | 20342 20320 20317 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20212006 + 130291; 240/1000, 20189403 + 130291; 240/1000, 20186808 + 130292; 240/1000) |  |
| `connect-portless-own` | 20,681 | 20,500 | -181 | -0.875% | 20686 20675 20681 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20555400 + 130301; 240/1000, 20545023 + 130291; 240/1000, 20550498 + 130291; 240/1000) | 20526 20500 20489 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20395546 + 130290; 240/1000, 20369319 + 130301; 240/1000, 20358410 + 130291; 240/1000) |  |
| `empty-leading-lines-own` | 14,650 | 14,649 | -1 | -0.007% | 14650 14648 14652 (4.1 s; others 137652 in 1; serving + others per window; warm/count watch frees: 14518828 + 130789; 240/1000, 14517166 + 130789; 240/1000, 14514725 + 137652; 240/1000) | 14663 14643 14649 (4.1 s; others 137652 in 1; serving + others per window; warm/count watch frees: 14532221 + 130793; 240/1000, 14511923 + 130734; 240/1000, 14511545 + 137652; 240/1000) |  |
| `long-method-head-own` | 22,334 | 22,334 | 0 | 0.000% | 22337 22334 22332 (4.2 s; others 128199 in 1; serving + others per window; warm/count watch frees: 22208398 + 128144; 240/1000, 22205929 + 128144; 240/1000, 22203791 + 128199; 240/1000) | 22342 22334 22332 (4.1 s; others 128254 in 1; serving + others per window; warm/count watch frees: 22213612 + 128114; 240/1000, 22206154 + 128254; 240/1000, 22203458 + 128254; 240/1000) |  |
| `short-method-head-own` | 15,392 | 15,389 | -3 | -0.019% | 15398 15392 15383 (4.1 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15269379 + 128254; 240/1000, 15263728 + 128144; 240/1000, 15254853 + 128199; 240/1000) | 15406 15389 15383 (4.0 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15278010 + 128169; 240/1000, 15260255 + 128254; 240/1000, 15254890 + 128199; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,649 | 44,659 | +10 | +0.022% | 44644 44669 44649 (5.1 s; others 153314 in 1; serving + others per window; warm/count watch frees: 44490572 + 153207; 240/1000, 44515239 + 153314; 240/1000, 44495424 + 153115; 240/1000) | 44678 44659 44646 (5.1 s; others 153331 in 1; serving + others per window; warm/count watch frees: 44524819 + 153039; 240/1000, 44506136 + 153170; 240/1000, 44492972 + 153331; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,643 | 44,673 | +30 | +0.067% | 44653 44633 44643 (5.2 s; others 153298 in 1; serving + others per window; warm/count watch frees: 44499655 + 153298; 240/1000, 44480236 + 153190; 240/1000, 44490070 + 153240; 240/1000) | 44676 44673 44664 (5.1 s; others 153357 in 1; serving + others per window; warm/count watch frees: 44522813 + 153135; 240/1000, 44519506 + 153357; 240/1000, 44510623 + 153091; 240/1000) |  |
| `many-request-fields-own` | 32,462 | 32,459 | -3 | -0.009% | 32462 32447 32472 (4.2 s; others 137858 in 1; serving + others per window; warm/count watch frees: 32331594 + 130733; 240/1000, 32309111 + 137858; 240/1000, 32341551 + 130679; 240/1000) | 32460 32459 32449 (4.1 s; others 137597 in 1; serving + others per window; warm/count watch frees: 32329049 + 130848; 240/1000, 32321591 + 137597; 240/1000, 32318364 + 130733; 240/1000) |  |
| `json-compressed-own` | 102,121 | 101,958 | -163 | -0.160% | 102121 102121 102122 (0.7 s; others 0 in 1) | 101958 101958 101957 (0.8 s; others 0 in 1) |  |
| `get-handed-own` | 13,061 | 12,897 | -164 | -1.256% | 13061 13061 13061 (0.6 s; others 0 in 1) | 12897 12897 12897 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,331 | 17,167 | -164 | -0.946% | 17331 17331 17331 (0.6 s; others 0 in 1) | 17167 17167 17167 (0.7 s; others 0 in 1) |  |
| `reset-own` | 23,469 | 23,304 | -165 | -0.703% | 23469 23385 23477 (3.0 s; others 152939 in 1; serving + others per window; warm/count watch frees: 23315856 + 152917; 240/1000, 23232486 + 152939; 240/1000, 23325651 + 151541; 240/1000) | 23305 23304 23118 (3.1 s; others 153027 in 1; serving + others per window; warm/count watch frees: 23153165 + 152147; 240/1000, 23151073 + 152921; 240/1000, 22964856 + 153027; 240/1000) |  |
| `unsendable-head-own` | 16,650 | 16,481 | -169 | -1.015% | 16659 16650 16650 (1.9 s; others 130423 in 1; serving + others per window; warm/count watch frees: 16528659 + 130423; 240/1000, 16519144 + 130413; 240/1000, 16519972 + 130413; 240/1000) | 16539 16481 16470 (1.9 s; others 130414 in 1; serving + others per window; warm/count watch frees: 16408550 + 130413; 240/1000, 16350761 + 130413; 240/1000, 16339986 + 130414; 240/1000) |  |
| `quiet-timeout-own` | 29,419 | 29,371 | -48 | -0.163% | 29434 29419 29419 (7.0 s; others 306843 in 1; serving + others per window; warm/count watch frees: 29129459 + 304969; 240/1000, 29112237 + 306843; 240/1000, 29112284 + 306349; 240/1000) | 29395 29361 29371 (7.0 s; others 307178 in 1; serving + others per window; warm/count watch frees: 29087725 + 307032; 240/1000, 29054035 + 306920; 240/1000, 29063686 + 307178; 240/1000) |  |
| `quiet-timeout-10-own` | 26,212 | 26,160 | -52 | -0.198% | 26230 26200 26212 (7.0 s; others 306978 in 1; serving + others per window; warm/count watch frees: 25922834 + 306978; 240/1000, 25892866 + 306798; 240/1000, 25906049 + 305894; 240/1000) | 26162 26154 26160 (7.1 s; others 307253 in 1; serving + others per window; warm/count watch frees: 25855847 + 306443; 240/1000, 25847075 + 307253; 240/1000, 25853128 + 306446; 240/1000) |  |
| `idle-feed-own` | 33,904 | 33,738 | -166 | -0.490% | 33902 33914 33904 (4.4 s; others 155471 in 1; serving + others per window; warm/count watch frees: 33765510 + 136581; 240/1000, 33758639 + 155471; 240/1000, 33766739 + 137010; 240/1000) | 33738 33731 33738 (3.8 s; others 136804 in 1; serving + others per window; warm/count watch frees: 33601621 + 136804; 240/1000, 33595677 + 134922; 240/1000, 33602000 + 136046; 240/1000) |  |
| `half-close-reply-own` | 28,816 | 28,834 | +18 | +0.062% | 28831 28816 28803 (2.1 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28700610 + 130344; 240/1000, 28685771 + 130344; 240/1000, 28672779 + 130344; 240/1000) | 28852 28830 28834 (2.1 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28721449 + 130334; 240/1000, 28700081 + 130344; 240/1000, 28703538 + 130344; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,092 | 26,146 | +54 | +0.207% | 26092 26092 26092 (task only; thread totals for context; 9.4 s; others 391614 in 1; serving + others per window; warm/count watch frees: 38563466 + 387661; 240/1000, 38525502 + 391614; 240/1000, 38508822 + 389516; 240/1000) | 26145 26146 26146 (task only; thread totals for context; 9.5 s; others 390788 in 1; serving + others per window; warm/count watch frees: 38611488 + 390788; 240/1000, 38557773 + 389623; 240/1000, 38549395 + 388341; 240/1000) |  |
| `closing-drain-own` | 26,042 | 26,028 | -14 | -0.054% | 26042 25927 26137 (2.0 s; others 136411 in 1; serving + others per window; warm/count watch frees: 25913811 + 128627; 240/1000, 25790156 + 136411; 240/1000, 26000633 + 136411; 240/1000) | 26153 26028 25922 (2.0 s; others 136411 in 1; serving + others per window; warm/count watch frees: 26023976 + 128627; 240/1000, 25891984 + 136411; 240/1000, 25785944 + 136409; 240/1000) |  |
| `body-reset-own` | 42,942 | 42,969 | +27 | +0.063% | 42942 42942 42946 (5.8 s; others 127198 in 1; serving + others per window; warm/count watch frees: 42816139 + 126217; 240/1000, 42815628 + 126371; 240/1000, 42819004 + 127198; 240/1000) | 42969 42968 42969 (5.6 s; others 126390 in 1; serving + others per window; warm/count watch frees: 42842135 + 126390; 240/1000, 42841970 + 126272; 240/1000, 42842252 + 126291; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,162 | 125,353 | +191 | +0.153% | 125210 125162 125150 (2.3 s; others 152752 in 1; serving + others per window; warm/count watch frees: 125058632 + 151370; 240/1000, 125009797 + 151838; 240/1000, 124997027 + 152752; 240/1000) | 125402 125353 125338 (2.4 s; others 152848 in 1; serving + others per window; warm/count watch frees: 125248853 + 152848; 240/1000, 125200656 + 152752; 240/1000, 125184931 + 152604; 240/1000) |  |
| `text-planned` | 8,808 | 8,644 | -164 | -1.862% | 8808 8808 8807 (0.7 s; others 0 in 1) | 8644 8644 8644 (0.6 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,468 | 9,304 | -164 | -1.732% | 9468 9468 9468 (0.6 s; others 0 in 1) | 9304 9304 9304 (0.6 s; others 0 in 1) |  |
| `words-deadline` | 10,505 | 10,417 | -88 | -0.838% | 10505 10505 10505 (0.7 s; others 0 in 1) | 10417 10417 10418 (0.6 s; others 0 in 1) |  |
| `words-compression` | 9,604 | 9,440 | -164 | -1.708% | 9604 9604 9604 (0.7 s; others 0 in 1) | 9440 9440 9440 (0.7 s; others 0 in 1) |  |
| `words-origins` | 8,808 | 8,643 | -165 | -1.873% | 8808 8808 8807 (0.7 s; others 0 in 1) | 8643 8643 8643 (0.6 s; others 0 in 1) |  |
| `words-error-pages` | 13,881 | 13,717 | -164 | -1.181% | 13881 13881 13881 (0.6 s; others 0 in 1) | 13717 13717 13717 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,216 | 6,221 | +5 | +0.080% | 6216 6213 6218 (0.6 s; others 0 in 1) | 6219 6221 6221 (0.7 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,631 | 10,632 | +1 | +0.009% | 10631 10631 10631 (0.7 s; others 0 in 1) | 10632 10632 10633 (0.7 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,500 | 7,501 | +1 | +0.013% | 7499 7500 7500 (0.6 s; others 0 in 1) | 7501 7499 7502 (0.7 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,705 | 11,710 | +5 | +0.043% | 11707 11704 11705 (0.7 s; others 0 in 1) | 11706 11710 11710 (0.6 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,218 | 6,222 | +4 | +0.064% | 6216 6218 6218 (0.7 s; others 0 in 1) | 6222 6222 6222 (0.7 s; others 0 in 1) |  |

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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,137,792) | 30,698,400 (31,137,792) 30,698,400 (31,137,792) 30,698,400 (31,141,888) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,192,832) 34,698,400 (35,201,024) | 34,698,400 (35,192,832) 34,698,400 (35,201,024) 34,698,400 (35,192,832) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,343,072 (8,818,688) 21,347,168 (8,826,880) | 21,347,168 (8,818,688) 21,347,168 (8,806,400) 21,347,168 (8,818,688) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,145,984) 30,698,400 (31,141,888) 30,698,400 (31,137,792) | 30,698,400 (31,137,792) 30,698,400 (31,145,984) 30,698,400 (31,145,984) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,201,024) 34,698,400 (35,196,928) 34,698,400 (35,196,928) | 34,698,400 (35,196,928) 34,698,400 (35,196,928) 34,698,400 (35,192,832) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,802,304) 21,347,168 (8,818,688) 21,347,168 (8,822,784) | 21,347,168 (8,826,880) 21,347,168 (8,802,304) 21,343,072 (8,814,592) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10530816 before, 41668608 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10457088 before, 41598976 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10334208 before, 41472000 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10399744 before, 41537536 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10645504 before, 41783296 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10526720 before, 41668608 after, 31141888 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10510336 before, 45707264 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10551296 before, 45744128 after, 35192832 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10338304 before, 45539328 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10326016 before, 45518848 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10264576 before, 45465600 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10510336 before, 45703168 after, 35192832 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10600448 before, 19423232 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 2: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10395648 before, 19214336 after, 8818688 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10653696 before, 19480576 after, 8826880 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10399744 before, 19218432 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1761 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10465280 before, 19271680 after, 8806400 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10334208 before, 19152896 after, 8818688 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10522624 before, 41668608 after, 31145984 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10604544 before, 41746432 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10489856 before, 41627648 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10448896 before, 41586688 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10502144 before, 41648128 after, 31145984 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10387456 before, 41533440 after, 31145984 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10555392 before, 45756416 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10465280 before, 45662208 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10649600 before, 45846528 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10223616 before, 45420544 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10657792 before, 45854720 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10498048 before, 45690880 after, 35192832 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10477568 before, 19279872 after, 8802304 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10424320 before, 19243008 after, 8818688 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10145792 before, 18968576 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10633216 before, 19460096 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10272768 before, 19075072 after, 8802304 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21343072 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10211328 before, 19025920 after, 8814592 grown, in 4096-byte pages)
```
