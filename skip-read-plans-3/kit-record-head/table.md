## What a request costs: `0f1e80de6` against `5ff590ad4`

**Declared measured: these counts are reported and decide nothing.** As counted they would pass. Read from the description: `Request path: measured`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,058 | 12,878 | -180 | -1.378% | 13058 13058 13058 (0.6 s; others 0 in 1) | 12879 12878 12878 (0.7 s; others 0 in 1) |  |
| `post` | 10,322 | 10,142 | -180 | -1.744% | 10322 10322 10322 (0.6 s; others 0 in 1) | 10142 10142 10142 (0.6 s; others 0 in 1) |  |
| `post-absolute` | 13,122 | 12,942 | -180 | -1.372% | 13122 13122 13122 (0.7 s; others 0 in 1) | 12942 12942 12943 (0.6 s; others 0 in 1) |  |
| `unstaged` | 9,929 | 9,749 | -180 | -1.813% | 9929 9929 9929 (0.7 s; others 0 in 1) | 9749 9749 9749 (0.7 s; others 0 in 1) |  |
| `pipeline` | 8,648 | 8,468 | -180 | -2.081% | 8648 8648 8648 (0.7 s; others 0 in 1) | 8468 8468 8468 (0.7 s; others 0 in 1) |  |
| `text` | 14,129 | 13,949 | -180 | -1.274% | 14129 14129 14129 (0.7 s; others 0 in 1) | 13949 13949 13949 (0.7 s; others 0 in 1) |  |
| `page` | 27,347 | 27,167 | -180 | -0.658% | 27348 27347 27347 (0.7 s; others 0 in 1) | 27167 27167 27167 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,522 | 19,343 | -179 | -0.917% | 19522 19522 19522 (0.8 s; others 0 in 1) | 19342 19343 19343 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,030 | 31,849 | -181 | -0.565% | 32030 32030 32030 (0.7 s; others 0 in 1) | 31850 31849 31849 (0.8 s; others 0 in 1) |  |
| `prefill-f32` | 19,233 | 19,054 | -179 | -0.931% | 19233 19233 19233 (0.7 s; others 0 in 1) | 19054 19054 19054 (0.7 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,279 | 19,098 | -181 | -0.939% | 19279 19279 19278 (0.7 s; others 0 in 1) | 19098 19098 19098 (0.8 s; others 0 in 1) |  |
| `prefill-f64` | 20,098 | 19,917 | -181 | -0.901% | 20097 20098 20098 (0.8 s; others 0 in 1) | 19917 19918 19917 (0.7 s; others 0 in 1) |  |
| `get-browser` | 19,579 | 19,399 | -180 | -0.919% | 19579 19579 19579 (0.6 s; others 0 in 1) | 19399 19399 19399 (0.7 s; others 0 in 1) |  |
| `text-browser` | 22,181 | 22,001 | -180 | -0.812% | 22181 22181 22181 (0.6 s; others 0 in 1) | 22001 22001 22001 (0.7 s; others 0 in 1) |  |
| `page-browser` | 205,824 | 205,636 | -188 | -0.091% | 205823 205824 205824 (1.1 s; others 236 in 1) | 205636 205636 205636 (1.3 s; others 255 in 1) |  |
| `get-any` | 12,976 | 12,797 | -179 | -1.379% | 12977 12976 12976 (0.8 s; others 0 in 1) | 12796 12797 12797 (0.8 s; others 0 in 1) |  |
| `unstaged-any` | 9,846 | 9,667 | -179 | -1.818% | 9847 9846 9846 (0.7 s; others 0 in 1) | 9667 9667 9667 (0.7 s; others 0 in 1) |  |
| `get-any-last` | 19,757 | 19,577 | -180 | -0.911% | 19757 19757 19757 (0.8 s; others 0 in 1) | 19578 19577 19577 (0.8 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,387 | 15,207 | -180 | -1.170% | 15386 15387 15387 (0.7 s; others 0 in 1) | 15207 15207 15207 (0.8 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,992 | 9,811 | -181 | -1.811% | 9992 9992 9991 (0.7 s; others 0 in 1) | 9811 9811 9812 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,945 | 22,766 | -179 | -0.780% | 22945 22945 22945 (0.7 s; others 0 in 1) | 22766 22766 22765 (0.7 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,089 | 22,909 | -180 | -0.780% | 23089 23089 23090 (0.8 s; others 0 in 1) | 22909 22909 22909 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,854 | 9,674 | -180 | -1.827% | 9854 9854 9854 (0.6 s; others 0 in 1) | 9674 9674 9674 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,991 | 9,811 | -180 | -1.802% | 9992 9991 9991 (0.6 s; others 0 in 1) | 9811 9811 9812 (0.5 s; others 0 in 1) |  |
| `unstaged-fields` | 12,033 | 11,853 | -180 | -1.496% | 12033 12033 12033 (0.7 s; others 0 in 1) | 11853 11853 11853 (0.7 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,305 | 9,124 | -181 | -1.945% | 9304 9305 9305 (0.7 s; others 0 in 1) | 9125 9124 9124 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,025 | 7,844 | -181 | -2.255% | 8024 8025 8025 (0.7 s; others 0 in 1) | 7844 7844 7844 (0.6 s; others 0 in 1) |  |
| `media` | 14,022 | 13,842 | -180 | -1.284% | 14022 14022 14022 (0.7 s; others 0 in 1) | 13842 13842 13842 (0.8 s; others 0 in 1) |  |
| `media-stream` | 16,379 | 16,199 | -180 | -1.099% | 16379 16379 16379 (0.8 s; others 0 in 1) | 16199 16199 16199 (0.7 s; others 0 in 1) |  |
| `json` | 14,385 | 14,205 | -180 | -1.251% | 14385 14385 14386 (0.8 s; others 0 in 1) | 14206 14205 14205 (0.8 s; others 0 in 1) |  |
| `json-prose` | 20,693 | 20,513 | -180 | -0.870% | 20693 20693 20693 (0.8 s; others 0 in 1) | 20513 20513 20513 (0.8 s; others 0 in 1) |  |
| `json-read-host` | 8,241 | 8,062 | -179 | -2.172% | 8241 8241 8241 (0.6 s; others 0 in 1) | 8061 8062 8062 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,082 | 8,903 | -179 | -1.971% | 9082 9082 9082 (0.7 s; others 0 in 1) | 8902 8903 8903 (0.7 s; others 0 in 1) |  |
| `json-read-nginx` | 9,826 | 9,646 | -180 | -1.832% | 9827 9826 9826 (0.7 s; others 0 in 1) | 9647 9646 9646 (0.7 s; others 0 in 1) |  |
| `json-read-node` | 11,065 | 10,885 | -180 | -1.627% | 11065 11065 11065 (0.6 s; others 0 in 1) | 10885 10885 10885 (0.7 s; others 0 in 1) |  |
| `json-read-node-auth` | 11,634 | 11,453 | -181 | -1.556% | 11633 11634 11634 (0.7 s; others 0 in 1) | 11453 11453 11453 (0.7 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,597 | 18,416 | -181 | -0.973% | 18597 18597 18596 (0.8 s; others 0 in 1) | 18416 18416 18416 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 12,676 | 12,495 | -181 | -1.428% | 12675 12676 12676 (0.6 s; others 0 in 1) | 12495 12495 12496 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 12,717 | 12,538 | -179 | -1.408% | 12718 12717 12717 (0.8 s; others 0 in 1) | 12537 12538 12538 (0.7 s; others 0 in 1) |  |
| `json-read-identity` | 12,438 | 12,257 | -181 | -1.455% | 12438 12438 12438 (0.7 s; others 0 in 1) | 12257 12257 12257 (0.7 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 13,035 | 12,856 | -179 | -1.373% | 13035 13035 13035 (0.7 s; others 0 in 1) | 12856 12856 12856 (0.7 s; others 0 in 1) |  |
| `json-read-api-key` | 14,548 | 14,368 | -180 | -1.237% | 14548 14548 14548 (0.7 s; others 0 in 1) | 14368 14368 14368 (0.8 s; others 0 in 1) |  |
| `json-read-wide` | 15,462 | 15,282 | -180 | -1.164% | 15462 15462 15462 (0.8 s; others 0 in 1) | 15282 15282 15282 (0.8 s; others 0 in 1) |  |
| `json-write` | 10,657 | 10,477 | -180 | -1.689% | 10657 10657 10657 (0.7 s; others 0 in 1) | 10477 10477 10477 (0.7 s; others 0 in 1) |  |
| `json-write-origin` | 13,070 | 12,890 | -180 | -1.377% | 13070 13071 13070 (0.8 s; others 0 in 1) | 12890 12890 12890 (0.7 s; others 0 in 1) |  |
| `json-write-cross-site` | 18,308 | 18,129 | -179 | -0.978% | 18308 18308 18308 (0.7 s; others 0 in 1) | 18129 18128 18129 (0.6 s; others 0 in 1) |  |
| `json-write-cookie` | 10,996 | 10,816 | -180 | -1.637% | 10996 10995 10996 (0.7 s; others 0 in 1) | 10816 10816 10816 (0.6 s; others 0 in 1) |  |
| `json-write-api-key` | 17,507 | 17,327 | -180 | -1.028% | 17507 17507 17507 (0.6 s; others 0 in 1) | 17327 17327 17327 (0.7 s; others 0 in 1) |  |
| `json-write-browser` | 25,077 | 24,897 | -180 | -0.718% | 25077 25077 25077 (0.7 s; others 0 in 1) | 24897 24897 24897 (0.7 s; others 0 in 1) |  |
| `json-value` | 417,322 | 417,147 | -175 | -0.042% | 417322 417318 417325 (2.6 s; others 746 in 1) | 417149 417126 417147 (2.8 s; others 746 in 1) |  |
| `post-fields` | 17,287 | 17,107 | -180 | -1.041% | 17287 17287 17287 (0.8 s; others 0 in 1) | 17107 17107 17107 (0.7 s; others 0 in 1) |  |
| `post-api-key` | 17,532 | 17,352 | -180 | -1.027% | 17533 17532 17532 (0.6 s; others 0 in 1) | 17352 17352 17353 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,139 | 16,959 | -180 | -1.050% | 17139 17139 17139 (0.6 s; others 0 in 1) | 16959 16959 16959 (0.7 s; others 0 in 1) |  |
| `cookie-path` | 18,029 | 17,849 | -180 | -0.998% | 18029 18029 18029 (0.7 s; others 0 in 1) | 17849 17849 17849 (0.7 s; others 0 in 1) |  |
| `redirect-target` | 19,998 | 19,818 | -180 | -0.900% | 19998 19998 19998 (0.6 s; others 0 in 1) | 19818 19818 19818 (0.7 s; others 0 in 1) |  |
| `rebuilt-json` | 15,067 | 14,887 | -180 | -1.195% | 15067 15067 15067 (0.6 s; others 0 in 1) | 14887 14887 14887 (0.7 s; others 0 in 1) |  |
| `static-get` | 19,846 | 19,666 | -180 | -0.907% | 19846 19846 19845 (0.8 s; others 0 in 1) | 19665 19666 19666 (0.8 s; others 0 in 1) |  |
| `static-range` | 21,106 | 20,926 | -180 | -0.853% | 21107 21106 21106 (0.8 s; others 0 in 1) | 20926 20926 20927 (0.8 s; others 0 in 1) |  |
| `static-match-range` | 22,512 | 22,332 | -180 | -0.800% | 22513 22512 22512 (0.7 s; others 0 in 1) | 22332 22332 22332 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,549 | 22,369 | -180 | -0.798% | 22549 22549 22549 (0.7 s; others 0 in 1) | 22369 22369 22369 (0.7 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,691 | 22,511 | -180 | -0.793% | 22691 22691 22691 (0.7 s; others 0 in 1) | 22511 22511 22511 (0.7 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,266 | 23,086 | -180 | -0.774% | 23266 23266 23266 (0.7 s; others 0 in 1) | 23086 23086 23086 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 18,433 | 18,253 | -180 | -0.977% | 18433 18433 18433 (0.6 s; others 0 in 1) | 18253 18253 18253 (0.8 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,047 | 18,866 | -181 | -0.950% | 19047 19047 19047 (0.5 s; others 0 in 1) | 18867 18866 18866 (0.8 s; others 0 in 1) |  |
| `static-304-zstd` | 20,212 | 20,032 | -180 | -0.891% | 20212 20212 20212 (0.6 s; others 0 in 1) | 20032 20033 20032 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,217 | 22,037 | -180 | -0.810% | 22217 22217 22217 (0.8 s; others 0 in 1) | 22037 22037 22037 (0.7 s; others 0 in 1) |  |
| `screen-json` | 18,746 | 18,566 | -180 | -0.960% | 18746 18746 18746 (0.7 s; others 0 in 1) | 18566 18566 18566 (0.7 s; others 0 in 1) |  |
| `post-chunked` | 19,260 | 19,270 | +10 | +0.052% | 19260 19260 19260 (0.6 s; others 0 in 1) | 19270 19270 19270 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,068 | 46,106 | +38 | +0.082% | 46068 46068 46068 (1.0 s; others 255 in 1) | 46106 46106 46106 (0.8 s; others 0 in 1) |  |
| `get-10` | 15,135 | 14,954 | -181 | -1.196% | 15135 15135 15135 (0.7 s; others 0 in 1) | 14954 14954 14954 (0.7 s; others 0 in 1) |  |
| `options-star` | 15,087 | 14,907 | -180 | -1.193% | 15087 15087 15087 (0.7 s; others 0 in 1) | 14907 14907 14907 (0.7 s; others 0 in 1) |  |
| `connect-tunnel` | 20,350 | 20,155 | -195 | -0.958% | 20380 20350 20344 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20250014 + 130291; 240/1000, 20220077 + 130291; 240/1000, 20213786 + 130291; 240/1000) | 20164 20155 20147 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20033852 + 130291; 240/1000, 20024217 + 130301; 240/1000, 20016547 + 130292; 240/1000) |  |
| `connect-portless` | 20,552 | 20,313 | -239 | -1.163% | 20557 20511 20552 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20426202 + 130301; 240/1000, 20381044 + 130301; 240/1000, 20422084 + 130292; 240/1000) | 20332 20302 20313 (1.9 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20202119 + 130290; 240/1000, 20171242 + 130291; 240/1000, 20183084 + 130291; 240/1000) |  |
| `empty-leading-lines` | 14,682 | 14,677 | -5 | -0.034% | 14686 14682 14663 (4.0 s; others 130735 in 1; serving + others per window; warm/count watch frees: 14555500 + 130682; 240/1000, 14551133 + 130735; 240/1000, 14532438 + 130696; 240/1000) | 14682 14677 14667 (3.9 s; others 130793 in 1; serving + others per window; warm/count watch frees: 14551323 + 130793; 240/1000, 14546115 + 130789; 240/1000, 14536641 + 130735; 240/1000) |  |
| `long-method-head` | 22,364 | 22,370 | +6 | +0.027% | 22388 22360 22364 (4.2 s; others 129676 in 1; serving + others per window; warm/count watch frees: 22260116 + 128199; 240/1000, 22230701 + 129676; 240/1000, 22234598 + 129676; 240/1000) | 22383 22370 22362 (4.1 s; others 129786 in 1; serving + others per window; warm/count watch frees: 22254952 + 128169; 240/1000, 22241405 + 128199; 240/1000, 22231957 + 129786; 240/1000) |  |
| `short-method-head` | 15,420 | 15,412 | -8 | -0.052% | 15426 15416 15420 (4.3 s; others 129924 in 1; serving + others per window; warm/count watch frees: 15296060 + 129924; 240/1000, 15286152 + 129676; 240/1000, 15290171 + 129786; 240/1000) | 15428 15412 15407 (4.1 s; others 128199 in 1; serving + others per window; warm/count watch frees: 15299829 + 128171; 240/1000, 15283427 + 128198; 240/1000, 15279155 + 128199; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,588 | 44,589 | +1 | +0.002% | 44574 44588 44589 (5.1 s; others 153240 in 1; serving + others per window; warm/count watch frees: 44421405 + 153092; 240/1000, 44435349 + 153091; 240/1000, 44436128 + 153240; 240/1000) | 44619 44584 44589 (5.0 s; others 153098 in 1; serving + others per window; warm/count watch frees: 44465967 + 153080; 240/1000, 44431350 + 153055; 240/1000, 44435951 + 153098; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,584 | 44,584 | 0 | 0.000% | 44584 44583 44585 (5.0 s; others 153170 in 1; serving + others per window; warm/count watch frees: 44431120 + 153091; 240/1000, 44429608 + 153093; 240/1000, 44431666 + 153170; 240/1000) | 44584 44580 44601 (5.1 s; others 153277 in 1; serving + others per window; warm/count watch frees: 44430314 + 153277; 240/1000, 44426573 + 153079; 240/1000, 44447683 + 153112; 240/1000) |  |
| `many-request-fields` | 32,481 | 32,475 | -6 | -0.018% | 32486 32470 32481 (4.1 s; others 130792 in 1; serving + others per window; warm/count watch frees: 32355488 + 130792; 240/1000, 32339611 + 130788; 240/1000, 32350197 + 130679; 240/1000) | 32496 32473 32475 (4.0 s; others 130794 in 1; serving + others per window; warm/count watch frees: 32365663 + 130794; 240/1000, 32342290 + 130733; 240/1000, 32344293 + 130679; 240/1000) |  |
| `unstaged-any-long-split` | 31,433 | 31,253 | -180 | -0.573% | 31433 31433 31433 (4.1 s; others 1020 in 1) | 31253 31253 31253 (3.8 s; others 1020 in 1) |  |
| `close` | 22,935 | 22,744 | -191 | -0.833% | 22977 22935 22935 (1.9 s; others 130335 in 1; serving + others per window; warm/count watch frees: 22847060 + 130335; 240/1000, 22805057 + 130335; 240/1000, 22805122 + 130335; 240/1000) | 22746 22744 22735 (1.9 s; others 130336 in 1; serving + others per window; warm/count watch frees: 22615752 + 130335; 240/1000, 22613456 + 130335; 240/1000, 22604787 + 130336; 240/1000) |  |
| `switch` | 36,524 | 36,319 | -205 | -0.561% | 36533 36524 36518 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 36396889 + 136449; 240/1000, 36387192 + 136449; 240/1000, 36381145 + 136459; 240/1000) | 36346 36311 36319 (1.9 s; others 136449 in 1; serving + others per window; warm/count watch frees: 36209805 + 136448; 240/1000, 36174896 + 136449; 240/1000, 36182687 + 136449; 240/1000) |  |
| `get-log` | 15,194 | 15,014 | -180 | -1.185% | 15194 15194 15194 (0.6 s; others 0 in 1) | 15014 15014 15014 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,058 | 12,878 | -180 | -1.378% | 13058 13058 13058 (0.6 s; others 0 in 1) | 12878 12878 12878 (0.7 s; others 0 in 1) |  |
| `post-own` | 10,322 | 10,142 | -180 | -1.744% | 10322 10322 10322 (0.6 s; others 0 in 1) | 10142 10142 10142 (0.6 s; others 0 in 1) |  |
| `unstaged-own` | 9,928 | 9,749 | -179 | -1.803% | 9928 9928 9929 (0.6 s; others 0 in 1) | 9749 9749 9749 (0.7 s; others 0 in 1) |  |
| `pipeline-own` | 8,647 | 8,467 | -180 | -2.082% | 8648 8647 8647 (0.6 s; others 0 in 1) | 8467 8467 8467 (0.6 s; others 0 in 1) |  |
| `get-browser-own` | 19,578 | 19,398 | -180 | -0.919% | 19578 19578 19578 (0.6 s; others 0 in 1) | 19398 19398 19398 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 205,824 | 205,635 | -189 | -0.092% | 205823 205824 205824 (0.9 s; others 0 in 1) | 205634 205635 205635 (0.8 s; others 0 in 1) |  |
| `unstaged-any-long-own` | 22,945 | 22,765 | -180 | -0.784% | 22945 22945 22945 (0.7 s; others 0 in 1) | 22765 22765 22765 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,433 | 31,253 | -180 | -0.573% | 31433 31433 31433 (3.7 s; others 1020 in 1) | 31253 31253 31253 (3.8 s; others 1020 in 1) |  |
| `post-chunked-own` | 19,260 | 19,270 | +10 | +0.052% | 19260 19260 19260 (0.6 s; others 0 in 1) | 19270 19270 19270 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,068 | 46,106 | +38 | +0.082% | 46068 46068 46068 (0.7 s; others 0 in 1) | 46106 46106 46106 (0.7 s; others 0 in 1) |  |
| `close-own` | 22,946 | 22,731 | -215 | -0.937% | 22946 22935 22998 (1.9 s; others 130335 in 1; serving + others per window; warm/count watch frees: 22816097 + 130335; 240/1000, 22805130 + 130335; 240/1000, 22868116 + 130334; 240/1000) | 22756 22730 22731 (1.9 s; others 130345 in 1; serving + others per window; warm/count watch frees: 22626096 + 130345; 240/1000, 22599898 + 130335; 240/1000, 22600747 + 130336; 240/1000) |  |
| `switch-own` | 36,528 | 36,333 | -195 | -0.534% | 36543 36528 36519 (2.1 s; others 136459 in 1; serving + others per window; warm/count watch frees: 36406368 + 136459; 240/1000, 36391848 + 136449; 240/1000, 36382498 + 136449; 240/1000) | 36335 36333 36318 (2.0 s; others 136449 in 1; serving + others per window; warm/count watch frees: 36198379 + 136449; 240/1000, 36196237 + 136449; 240/1000, 36181271 + 136449; 240/1000) |  |
| `get-10-own` | 15,135 | 14,955 | -180 | -1.189% | 15135 15135 15135 (0.6 s; others 0 in 1) | 14955 14955 14955 (0.6 s; others 0 in 1) |  |
| `options-star-own` | 15,087 | 14,907 | -180 | -1.193% | 15087 15087 15087 (0.6 s; others 0 in 1) | 14907 14907 14907 (0.6 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,370 | 20,181 | -189 | -0.928% | 20454 20348 20370 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20324168 + 130301; 240/1000, 20217736 + 130291; 240/1000, 20239854 + 130290; 240/1000) | 20189 20181 20168 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20058286 + 130301; 240/1000, 20050488 + 130291; 240/1000, 20037804 + 130292; 240/1000) |  |
| `connect-portless-own` | 20,522 | 20,323 | -199 | -0.970% | 20559 20522 20505 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20429093 + 130290; 240/1000, 20392016 + 130291; 240/1000, 20374695 + 130301; 240/1000) | 20347 20322 20323 (1.9 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20216913 + 130301; 240/1000, 20191695 + 130291; 240/1000, 20192493 + 130292; 240/1000) |  |
| `empty-leading-lines-own` | 14,683 | 14,676 | -7 | -0.048% | 14691 14683 14671 (4.0 s; others 130789 in 1; serving + others per window; warm/count watch frees: 14560425 + 130683; 240/1000, 14552709 + 130789; 240/1000, 14540016 + 130679; 240/1000) | 14676 14676 14676 (4.2 s; others 137800 in 1; serving + others per window; warm/count watch frees: 14545383 + 130738; 240/1000, 14538249 + 137597; 240/1000, 14538057 + 137800; 240/1000) |  |
| `long-method-head-own` | 22,362 | 22,363 | +1 | +0.004% | 22377 22355 22362 (4.0 s; others 128199 in 1; serving + others per window; warm/count watch frees: 22249292 + 128169; 240/1000, 22226865 + 128199; 240/1000, 22233758 + 128144; 240/1000) | 22373 22363 22361 (4.0 s; others 128254 in 1; serving + others per window; warm/count watch frees: 22244887 + 128169; 240/1000, 22235021 + 128199; 240/1000, 22232846 + 128254; 240/1000) |  |
| `short-method-head-own` | 15,416 | 15,412 | -4 | -0.026% | 15419 15408 15416 (4.0 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15290504 + 128116; 240/1000, 15280153 + 128254; 240/1000, 15288128 + 128144; 240/1000) | 15429 15412 15408 (4.0 s; others 129786 in 1; serving + others per window; warm/count watch frees: 15300988 + 128169; 240/1000, 15282317 + 129786; 240/1000, 15279919 + 128199; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,576 | 44,597 | +21 | +0.047% | 44576 44563 44577 (5.0 s; others 153129 in 1; serving + others per window; warm/count watch frees: 44422537 + 153127; 240/1000, 44410189 + 153091; 240/1000, 44424256 + 153129; 240/1000) | 44597 44587 44605 (4.9 s; others 153148 in 1; serving + others per window; warm/count watch frees: 44443514 + 153080; 240/1000, 44434042 + 153148; 240/1000, 44452332 + 153079; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,593 | 44,601 | +8 | +0.018% | 44603 44593 44559 (5.0 s; others 153189 in 1; serving + others per window; warm/count watch frees: 44450143 + 153111; 240/1000, 44440265 + 153189; 240/1000, 44405613 + 153153; 240/1000) | 44601 44582 44611 (5.2 s; others 153370 in 1; serving + others per window; warm/count watch frees: 44447712 + 153130; 240/1000, 44428749 + 153148; 240/1000, 44457467 + 153370; 240/1000) |  |
| `many-request-fields-own` | 32,469 | 32,476 | +7 | +0.022% | 32509 32469 32469 (4.2 s; others 136096 in 1; serving + others per window; warm/count watch frees: 32373285 + 136096; 240/1000, 32338439 + 130734; 240/1000, 32338675 + 130734; 240/1000) | 32485 32476 32471 (4.1 s; others 130789 in 1; serving + others per window; warm/count watch frees: 32354584 + 130738; 240/1000, 32344961 + 130734; 240/1000, 32340472 + 130789; 240/1000) |  |
| `json-compressed-own` | 101,603 | 101,423 | -180 | -0.177% | 101603 101603 101603 (0.8 s; others 0 in 1) | 101423 101423 101423 (0.8 s; others 0 in 1) |  |
| `get-handed-own` | 13,058 | 12,878 | -180 | -1.378% | 13058 13058 13058 (0.7 s; others 0 in 1) | 12878 12878 12878 (0.6 s; others 0 in 1) |  |
| `get-10-log-own` | 17,332 | 17,152 | -180 | -1.039% | 17332 17332 17333 (0.7 s; others 0 in 1) | 17152 17152 17153 (0.6 s; others 0 in 1) |  |
| `reset-own` | 23,408 | 23,167 | -241 | -1.030% | 23408 23422 23239 (2.9 s; others 152964 in 1; serving + others per window; warm/count watch frees: 23255323 + 152953; 240/1000, 23268933 + 152962; 240/1000, 23085890 + 152964; 240/1000) | 23167 23232 23086 (2.9 s; others 152916 in 1; serving + others per window; warm/count watch frees: 23015198 + 152111; 240/1000, 23079475 + 152916; 240/1000, 22934101 + 151607; 240/1000) |  |
| `unsendable-head-own` | 16,592 | 16,404 | -188 | -1.133% | 16600 16592 16586 (1.8 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16469158 + 130413; 240/1000, 16462031 + 130209; 240/1000, 16456281 + 130210; 240/1000) | 16442 16394 16404 (1.8 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16311355 + 130413; 240/1000, 16263822 + 130413; 240/1000, 16273359 + 130210; 240/1000) |  |
| `quiet-timeout-own` | 29,366 | 29,285 | -81 | -0.276% | 29398 29363 29366 (7.1 s; others 309347 in 1; serving + others per window; warm/count watch frees: 29088345 + 309347; 240/1000, 29055273 + 307460; 240/1000, 29059350 + 306322; 240/1000) | 29287 29280 29285 (7.1 s; others 309031 in 1; serving + others per window; warm/count watch frees: 28980504 + 306849; 240/1000, 28971035 + 309031; 240/1000, 28978720 + 306229; 240/1000) |  |
| `quiet-timeout-10-own` | 26,160 | 26,081 | -79 | -0.302% | 26166 26151 26160 (7.2 s; others 309431 in 1; serving + others per window; warm/count watch frees: 25858174 + 308044; 240/1000, 25841503 + 309431; 240/1000, 25851418 + 308787; 240/1000) | 26081 26097 26067 (7.2 s; others 309274 in 1; serving + others per window; warm/count watch frees: 25774438 + 306886; 240/1000, 25788872 + 307961; 240/1000, 25757412 + 309274; 240/1000) |  |
| `idle-feed-own` | 33,847 | 33,670 | -177 | -0.523% | 33847 33851 33845 (3.6 s; others 137066 in 1; serving + others per window; warm/count watch frees: 33710122 + 137066; 240/1000, 33714388 + 137049; 240/1000, 33708152 + 136772; 240/1000) | 33670 33670 33670 (3.7 s; others 136785 in 1; serving + others per window; warm/count watch frees: 33533233 + 136785; 240/1000, 33532861 + 136785; 240/1000, 33533820 + 135879; 240/1000) |  |
| `half-close-reply-own` | 28,740 | 28,732 | -8 | -0.028% | 28753 28740 28617 (2.1 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28622208 + 130334; 240/1000, 28610104 + 130334; 240/1000, 28486358 + 130344; 240/1000) | 28749 28732 28725 (2.0 s; others 130344 in 1; serving + others per window; warm/count watch frees: 28618840 + 130334; 240/1000, 28601357 + 130344; 240/1000, 28594665 + 130334; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,052 | 26,069 | +17 | +0.065% | 26052 26052 26052 (task only; thread totals for context; 9.4 s; others 388527 in 1; serving + others per window; warm/count watch frees: 38482375 + 388527; 240/1000, 38496867 + 387046; 240/1000, 38457775 + 386690; 240/1000) | 26068 26069 26069 (task only; thread totals for context; 10.2 s; others 405435 in 1; serving + others per window; warm/count watch frees: 38518940 + 390389; 240/1000, 38746257 + 405435; 240/1000, 38545433 + 395874; 240/1000) |  |
| `closing-drain-own` | 25,915 | 25,884 | -31 | -0.120% | 25956 25915 25736 (2.3 s; others 137060 in 1; serving + others per window; warm/count watch frees: 25819288 + 137060; 240/1000, 25784938 + 130345; 240/1000, 25605703 + 130334; 240/1000) | 25756 25884 25960 (2.2 s; others 130345 in 1; serving + others per window; warm/count watch frees: 25625250 + 130334; 240/1000, 25753200 + 130344; 240/1000, 25829187 + 130345; 240/1000) |  |
| `body-reset-own` | 42,883 | 42,883 | 0 | 0.000% | 42883 42883 42879 (5.7 s; others 127217 in 1; serving + others per window; warm/count watch frees: 42755666 + 127179; 240/1000, 42755704 + 127217; 240/1000, 42752559 + 126314; 240/1000) | 42884 42883 42883 (5.4 s; others 126278 in 1; serving + others per window; warm/count watch frees: 42757270 + 126272; 240/1000, 42756835 + 126270; 240/1000, 42756991 + 126278; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,040 | 125,021 | -19 | -0.015% | 125089 125040 125022 (2.6 s; others 151733 in 1; serving + others per window; warm/count watch frees: 124937603 + 151733; 240/1000, 124888476 + 151042; 240/1000, 124870551 + 150997; 240/1000) | 125076 125021 125011 (2.9 s; others 153051 in 1; serving + others per window; warm/count watch frees: 124923438 + 153051; 240/1000, 124869671 + 151040; 240/1000, 124859783 + 150976; 240/1000) |  |
| `text-planned` | 8,668 | 8,488 | -180 | -2.077% | 8668 8668 8668 (0.7 s; others 0 in 1) | 8488 8488 8488 (0.6 s; others 0 in 1) |  |
| `text-planned-cookie` | 8,999 | 8,819 | -180 | -2.000% | 8999 8999 8999 (0.5 s; others 0 in 1) | 8819 8819 8819 (0.5 s; others 0 in 1) |  |
| `words-deadline` | 10,365 | 10,246 | -119 | -1.148% | 10365 10365 10365 (0.6 s; others 0 in 1) | 10246 10246 10246 (0.6 s; others 0 in 1) |  |
| `words-compression` | 9,085 | 8,906 | -179 | -1.970% | 9085 9085 9085 (0.5 s; others 0 in 1) | 8906 8906 8905 (0.5 s; others 0 in 1) |  |
| `words-origins` | 8,667 | 8,487 | -180 | -2.077% | 8667 8667 8667 (0.6 s; others 0 in 1) | 8487 8487 8487 (0.7 s; others 0 in 1) |  |
| `words-error-pages` | 13,873 | 13,693 | -180 | -1.297% | 13873 13873 13873 (0.6 s; others 0 in 1) | 13693 13693 13693 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,214 | 6,221 | +7 | +0.113% | 6214 6214 6212 (0.7 s; others 0 in 1) | 6221 6221 6221 (0.6 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,626 | 10,634 | +8 | +0.075% | 10626 10626 10624 (0.7 s; others 0 in 1) | 10634 10629 10634 (0.6 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,497 | 7,503 | +6 | +0.080% | 7494 7497 7497 (0.7 s; others 0 in 1) | 7503 7504 7502 (0.5 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,695 | 11,704 | +9 | +0.077% | 11695 11696 11692 (0.6 s; others 0 in 1) | 11704 11704 11704 (0.6 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,214 | 6,221 | +7 | +0.113% | 6214 6213 6214 (0.6 s; others 0 in 1) | 6221 6221 6221 (0.7 s; others 0 in 1) |  |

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
| `connect-tunnel` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields` (per connection) | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte` (per connection) | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unstaged-any-long-split` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `close` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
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
| `close-own` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch-own` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-10-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `options-star-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) | 17,000 and 17,000 frees (allocations/frees: serving 17,000/16,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `json-compressed-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 5,000 frees | 10,000 and 5,000 frees |  |
| `get-handed-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `get-10-log-own` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `reset-own` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unsendable-head-own` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees (allocations/frees: serving 16,000/15,000, others 0/1,000; warm/count watch frees 240/1000) | 16,000 and 16,000 frees (allocations/frees: serving 16,000/15,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-own` | 24.00 | 24.00 | 0 in 1,000 | 0.00% | 24,000 and 24,000 frees (allocations/frees: serving 24,000/23,000, others 0/1,000; warm/count watch frees 240/1000) | 24,000 and 24,000 frees (allocations/frees: serving 24,000/23,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-10-own` | 26.00 | 26.00 | 0 in 1,000 | 0.00% | 26,000 and 26,000 frees (allocations/frees: serving 26,000/25,000, others 0/1,000; warm/count watch frees 240/1000) | 26,000 and 26,000 frees (allocations/frees: serving 26,000/25,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `idle-feed-own` | 25.00 | 25.00 | 0 in 1,000 | 0.00% | 25,000 and 24,000 frees (allocations/frees: serving 25,000/23,000, others 0/1,000; warm/count watch frees 240/1000) | 25,000 and 24,000 frees (allocations/frees: serving 25,000/23,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `half-close-reply-own` | 24.00 | 24.00 | 0 in 1,000 | 0.00% | 24,000 and 24,000 frees (allocations/frees: serving 24,000/23,000, others 0/1,000; warm/count watch frees 240/1000) | 24,000 and 24,000 frees (allocations/frees: serving 24,000/23,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `abandoned-upload-cap-own` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `closing-drain-own` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `body-reset-own` | 33.00 | 33.00 | 0 in 1,000 | 0.00% | 33,000 and 31,000 frees (allocations/frees: serving 33,000/30,000, others 0/1,000; warm/count watch frees 240/1000) | 33,000 and 31,000 frees (allocations/frees: serving 33,000/30,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `stalled-offer-own` (per connection) | 110.00 | 110.00 | 0 in 1,000 | 0.00% | 110,000 and 108,000 frees (allocations/frees: serving 110,000/107,000, others 0/1,000; warm/count watch frees 240/1000) | 110,000 and 108,000 frees (allocations/frees: serving 110,000/107,000, others 0/1,000; warm/count watch frees 240/1000) |  |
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
| after one request | 30,698,272 | 30,698,272 | 0 | 0.00% | 16,384 | 30,698,272 (31,137,792) 30,698,272 (31,137,792) 30,698,272 (31,137,792) | 30,698,272 (31,137,792) 30,698,272 (31,137,792) 30,698,272 (31,137,792) |  |
| after three of a browser's requests | 34,698,144 | 34,698,144 | 0 | 0.00% | 16,384 | 34,698,144 (35,192,832) 34,698,144 (35,201,024) 34,698,144 (35,201,024) | 34,698,144 (35,196,928) 34,698,144 (35,196,928) 34,698,144 (35,196,928) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,826,880) 21,347,168 (8,818,688) 21,347,168 (8,826,880) | 21,355,360 (8,847,360) 21,347,168 (8,822,784) 21,347,168 (8,818,688) |  |
| after one request, own_http1 on | 30,698,272 | 30,698,272 | 0 | 0.00% | 16,384 | 30,698,272 (31,137,792) 30,698,272 (31,145,984) 30,698,272 (31,137,792) | 30,698,272 (31,137,792) 30,698,272 (31,137,792) 30,698,272 (31,145,984) |  |
| after three of a browser's requests, own_http1 on | 34,698,144 | 34,698,144 | 0 | 0.00% | 16,384 | 34,698,144 (35,201,024) 34,698,144 (35,201,024) 34,698,144 (35,196,928) | 34,698,144 (35,205,120) 34,698,144 (35,209,216) 34,698,144 (35,201,024) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,822,784) 21,347,168 (8,826,880) 21,347,168 (8,810,496) | 21,355,360 (8,851,456) 21,343,072 (8,818,688) 21,347,168 (8,826,880) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10412032 before, 41549824 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10592256 before, 41730048 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 3: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10182656 before, 41320448 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 1: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10395648 before, 41533440 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 2: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10391552 before, 41529344 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 3: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10694656 before, 41832448 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698144 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10276864 before, 45469696 after, 35192832 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698144 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10723328 before, 45924352 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698144 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10715136 before, 45916160 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698144 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10457088 before, 45654016 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698144 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10412032 before, 45608960 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698144 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10379264 before, 45576192 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10407936 before, 19234816 after, 8826880 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10313728 before, 19132416 after, 8818688 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10289152 before, 19116032 after, 8826880 grown, in 4096-byte pages)
head, before any byte, run 1: 21355360 live bytes; resident 1769 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10448896 before, 19296256 after, 8847360 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10186752 before, 19009536 after, 8822784 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10321920 before, 19140608 after, 8818688 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10477568 before, 41615360 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698272 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10571776 before, 41717760 after, 31145984 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10338304 before, 41476096 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10653696 before, 41791488 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698272 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10301440 before, 41439232 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698272 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10338304 before, 41484288 after, 31145984 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698144 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10620928 before, 45821952 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698144 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10592256 before, 45793280 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698144 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10395648 before, 45592576 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698144 live bytes; resident 7041 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10354688 before, 45559808 after, 35205120 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698144 live bytes; resident 7042 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10424320 before, 45633536 after, 35209216 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698144 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10559488 before, 45760512 after, 35201024 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10493952 before, 19316736 after, 8822784 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10326016 before, 19152896 after, 8826880 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1762 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10391552 before, 19202048 after, 8810496 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21355360 live bytes; resident 1770 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10448896 before, 19300352 after, 8851456 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10539008 before, 19357696 after, 8818688 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10526720 before, 19353600 after, 8826880 grown, in 4096-byte pages)
```

### Runs that gave no figure

- `allocations-body-reset-own.json` on base: `body reset trace expected result 1, got result:-4` (taken again, and counted)
