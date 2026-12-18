## What a request costs: `27bd3a628` against `0a7aac15e`

**Passes as counted.** No case's instruction count rises by more than +0.5% of base's, no case's allocations rise, idle memory does not rise, and both builds gave every case its answer. Read from the description: `Request path: counted`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,042 | 13,042 | 0 | 0.000% | 13042 13042 13042 (0.5 s; others 0 in 1) | 13042 13042 13042 (0.7 s; others 0 in 1) |  |
| `post` | 11,430 | 11,430 | 0 | 0.000% | 11430 11430 11430 (0.7 s; others 0 in 1) | 11430 11430 11429 (0.6 s; others 0 in 1) |  |
| `post-absolute` | 14,242 | 14,242 | 0 | 0.000% | 14242 14242 14242 (0.6 s; others 0 in 1) | 14242 14242 14242 (0.7 s; others 0 in 1) |  |
| `unstaged` | 9,912 | 9,912 | 0 | 0.000% | 9912 9912 9912 (0.5 s; others 0 in 1) | 9912 9913 9912 (0.5 s; others 0 in 1) |  |
| `pipeline` | 8,630 | 8,630 | 0 | 0.000% | 8630 8630 8630 (0.6 s; others 0 in 1) | 8630 8630 8630 (0.7 s; others 0 in 1) |  |
| `text` | 14,118 | 14,118 | 0 | 0.000% | 14118 14118 14118 (0.6 s; others 0 in 1) | 14118 14118 14118 (0.6 s; others 0 in 1) |  |
| `page` | 27,320 | 27,319 | -1 | -0.004% | 27320 27320 27319 (0.6 s; others 0 in 1) | 27319 27319 27319 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,494 | 19,494 | 0 | 0.000% | 19494 19494 19494 (0.5 s; others 0 in 1) | 19494 19494 19494 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,002 | 32,002 | 0 | 0.000% | 32001 32002 32002 (0.5 s; others 0 in 1) | 32002 32002 32002 (0.6 s; others 0 in 1) |  |
| `prefill-f32` | 19,191 | 19,191 | 0 | 0.000% | 19191 19191 19191 (0.7 s; others 0 in 1) | 19191 19191 19191 (0.7 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,231 | 19,231 | 0 | 0.000% | 19231 19231 19231 (0.6 s; others 0 in 1) | 19231 19231 19231 (0.6 s; others 0 in 1) |  |
| `prefill-f64` | 20,054 | 20,054 | 0 | 0.000% | 20054 20054 20054 (0.6 s; others 0 in 1) | 20054 20054 20054 (0.6 s; others 0 in 1) |  |
| `get-browser` | 19,575 | 19,575 | 0 | 0.000% | 19575 19576 19575 (0.6 s; others 0 in 1) | 19576 19575 19575 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,183 | 22,183 | 0 | 0.000% | 22183 22183 22183 (0.6 s; others 0 in 1) | 22183 22183 22183 (0.6 s; others 0 in 1) |  |
| `page-browser` | 205,792 | 205,824 | +32 | +0.016% | 205792 205793 205792 (1.0 s; others 243 in 1) | 205825 205824 205824 (0.9 s; others 243 in 1) |  |
| `get-any` | 12,958 | 12,958 | 0 | 0.000% | 12958 12958 12958 (0.7 s; others 0 in 1) | 12958 12958 12958 (0.7 s; others 0 in 1) |  |
| `unstaged-any` | 9,828 | 9,828 | 0 | 0.000% | 9829 9828 9828 (0.6 s; others 0 in 1) | 9828 9828 9828 (0.6 s; others 0 in 1) |  |
| `get-any-last` | 19,748 | 19,748 | 0 | 0.000% | 19748 19748 19748 (0.6 s; others 0 in 1) | 19748 19748 19748 (0.7 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,379 | 15,379 | 0 | 0.000% | 15379 15379 15379 (0.6 s; others 0 in 1) | 15379 15379 15379 (0.7 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,973 | 9,974 | +1 | +0.010% | 9973 9973 9973 (0.6 s; others 0 in 1) | 9974 9974 9974 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,927 | 22,927 | 0 | 0.000% | 22927 22927 22927 (0.7 s; others 0 in 1) | 22927 22927 22927 (0.6 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,071 | 23,071 | 0 | 0.000% | 23071 23071 23071 (0.7 s; others 0 in 1) | 23071 23071 23071 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,836 | 9,836 | 0 | 0.000% | 9836 9836 9836 (0.6 s; others 0 in 1) | 9836 9836 9836 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,975 | 9,975 | 0 | 0.000% | 9975 9975 9975 (0.7 s; others 0 in 1) | 9975 9976 9975 (0.7 s; others 0 in 1) |  |
| `unstaged-fields` | 12,017 | 12,017 | 0 | 0.000% | 12017 12017 12017 (0.6 s; others 0 in 1) | 12017 12017 12017 (0.6 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,288 | 9,288 | 0 | 0.000% | 9288 9288 9288 (0.6 s; others 0 in 1) | 9288 9288 9288 (0.7 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,007 | 8,007 | 0 | 0.000% | 8007 8007 8007 (0.6 s; others 0 in 1) | 8007 8007 8007 (0.7 s; others 0 in 1) |  |
| `media` | 14,011 | 14,011 | 0 | 0.000% | 14011 14011 14011 (0.7 s; others 0 in 1) | 14011 14011 14011 (0.7 s; others 0 in 1) |  |
| `media-stream` | 16,334 | 16,350 | +16 | +0.098% | 16334 16334 16334 (0.7 s; others 0 in 1) | 16350 16350 16350 (0.6 s; others 0 in 1) |  |
| `json` | 14,374 | 14,374 | 0 | 0.000% | 14374 14374 14374 (0.7 s; others 0 in 1) | 14375 14374 14374 (0.7 s; others 0 in 1) |  |
| `json-prose` | 20,654 | 20,654 | 0 | 0.000% | 20654 20654 20654 (0.7 s; others 0 in 1) | 20654 20654 20654 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 8,887 | 8,886 | -1 | -0.011% | 8887 8887 8886 (0.6 s; others 0 in 1) | 8886 8886 8886 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 10,381 | 10,381 | 0 | 0.000% | 10381 10381 10381 (0.6 s; others 0 in 1) | 10381 10382 10381 (0.7 s; others 0 in 1) |  |
| `json-read-nginx` | 11,551 | 11,551 | 0 | 0.000% | 11551 11551 11551 (0.6 s; others 0 in 1) | 11551 11551 11551 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 13,750 | 13,750 | 0 | 0.000% | 13750 13750 13750 (0.7 s; others 0 in 1) | 13750 13750 13750 (0.6 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,729 | 14,729 | 0 | 0.000% | 14729 14729 14729 (0.6 s; others 0 in 1) | 14729 14729 14729 (0.7 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,562 | 18,562 | 0 | 0.000% | 18562 18562 18562 (0.7 s; others 0 in 1) | 18562 18563 18562 (0.6 s; others 0 in 1) |  |
| `json-read-browser` | 16,767 | 16,767 | 0 | 0.000% | 16767 16767 16767 (0.6 s; others 0 in 1) | 16767 16767 16767 (0.5 s; others 0 in 1) |  |
| `json-read-corten` | 16,815 | 16,815 | 0 | 0.000% | 16815 16815 16815 (0.7 s; others 0 in 1) | 16815 16815 16815 (0.7 s; others 0 in 1) |  |
| `json-read-identity` | 16,352 | 16,352 | 0 | 0.000% | 16352 16352 16352 (0.6 s; others 0 in 1) | 16352 16352 16352 (0.6 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 17,397 | 17,397 | 0 | 0.000% | 17397 17397 17397 (0.7 s; others 0 in 1) | 17397 17397 17397 (0.7 s; others 0 in 1) |  |
| `json-read-api-key` | 14,527 | 14,527 | 0 | 0.000% | 14527 14527 14527 (0.7 s; others 0 in 1) | 14527 14527 14527 (0.6 s; others 0 in 1) |  |
| `json-read-wide` | 21,128 | 21,128 | 0 | 0.000% | 21128 21128 21128 (0.6 s; others 0 in 1) | 21128 21128 21128 (0.7 s; others 0 in 1) |  |
| `json-write` | 11,415 | 11,415 | 0 | 0.000% | 11415 11415 11415 (0.6 s; others 0 in 1) | 11415 11415 11415 (0.6 s; others 0 in 1) |  |
| `json-write-origin` | 13,971 | 13,971 | 0 | 0.000% | 13971 13971 13971 (0.6 s; others 0 in 1) | 13971 13971 13971 (0.6 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,494 | 19,494 | 0 | 0.000% | 19494 19494 19494 (0.6 s; others 0 in 1) | 19494 19494 19494 (0.7 s; others 0 in 1) |  |
| `json-write-cookie` | 12,075 | 12,075 | 0 | 0.000% | 12075 12075 12075 (0.6 s; others 0 in 1) | 12075 12075 12075 (0.6 s; others 0 in 1) |  |
| `json-write-api-key` | 17,496 | 17,496 | 0 | 0.000% | 17496 17496 17496 (0.6 s; others 0 in 1) | 17496 17496 17496 (0.6 s; others 0 in 1) |  |
| `json-write-browser` | 25,089 | 25,089 | 0 | 0.000% | 25089 25089 25089 (0.6 s; others 0 in 1) | 25089 25089 25089 (0.7 s; others 0 in 1) |  |
| `json-value` | 418,028 | 418,041 | +13 | +0.003% | 418028 418028 418029 (1.6 s; others 236 in 1) | 418041 418042 418041 (1.7 s; others 236 in 1) |  |
| `post-fields` | 17,275 | 17,275 | 0 | 0.000% | 17275 17275 17275 (0.6 s; others 0 in 1) | 17275 17275 17275 (0.6 s; others 0 in 1) |  |
| `post-api-key` | 17,531 | 17,531 | 0 | 0.000% | 17531 17531 17531 (0.6 s; others 0 in 1) | 17531 17531 17531 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,129 | 17,129 | 0 | 0.000% | 17129 17129 17129 (0.6 s; others 0 in 1) | 17129 17129 17129 (0.6 s; others 0 in 1) |  |
| `cookie-path` | 18,013 | 18,013 | 0 | 0.000% | 18013 18013 18013 (0.6 s; others 0 in 1) | 18013 18013 18013 (0.6 s; others 0 in 1) |  |
| `redirect-target` | 19,958 | 19,958 | 0 | 0.000% | 19958 19958 19958 (0.6 s; others 0 in 1) | 19958 19958 19958 (0.6 s; others 0 in 1) |  |
| `rebuilt-json` | 15,039 | 15,039 | 0 | 0.000% | 15039 15039 15039 (0.6 s; others 0 in 1) | 15039 15039 15040 (0.7 s; others 0 in 1) |  |
| `static-get` | 19,826 | 19,825 | -1 | -0.005% | 19826 19826 19826 (0.7 s; others 0 in 1) | 19825 19825 19825 (0.6 s; others 0 in 1) |  |
| `static-range` | 21,092 | 21,091 | -1 | -0.005% | 21092 21092 21092 (0.7 s; others 0 in 1) | 21091 21091 21091 (0.7 s; others 0 in 1) |  |
| `static-match-range` | 22,506 | 22,503 | -3 | -0.013% | 22506 22506 22506 (0.7 s; others 0 in 1) | 22503 22503 22503 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,528 | 22,527 | -1 | -0.004% | 22531 22527 22528 (0.7 s; others 0 in 1) | 22527 22527 22527 (0.7 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,685 | 22,681 | -4 | -0.018% | 22685 22685 22685 (0.7 s; others 0 in 1) | 22681 22681 22681 (0.6 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,247 | 23,244 | -3 | -0.013% | 23247 23247 23244 (0.8 s; others 0 in 1) | 23244 23244 23244 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 18,406 | 18,405 | -1 | -0.005% | 18406 18406 18406 (0.7 s; others 0 in 1) | 18405 18405 18405 (0.7 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,029 | 19,019 | -10 | -0.053% | 19029 19029 19029 (0.7 s; others 0 in 1) | 19019 19019 19019 (0.7 s; others 0 in 1) |  |
| `static-304-zstd` | 20,182 | 20,182 | 0 | 0.000% | 20183 20182 20182 (0.6 s; others 0 in 1) | 20182 20182 20182 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,192 | 22,189 | -3 | -0.014% | 22192 22192 22192 (0.7 s; others 0 in 1) | 22189 22189 22189 (0.6 s; others 0 in 1) |  |
| `screen-json` | 18,647 | 18,647 | 0 | 0.000% | 18647 18647 18647 (0.7 s; others 0 in 1) | 18647 18647 18647 (0.5 s; others 0 in 1) |  |
| `post-chunked` | 20,598 | 20,595 | -3 | -0.015% | 20598 20598 20598 (0.6 s; others 0 in 1) | 20595 20595 20596 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 47,383 | 47,381 | -2 | -0.004% | 47384 47383 47383 (0.7 s; others 0 in 1) | 47381 47381 47381 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,084 | 15,085 | +1 | +0.007% | 15084 15084 15085 (0.5 s; others 0 in 1) | 15085 15085 15085 (0.6 s; others 0 in 1) |  |
| `options-star` | 15,061 | 15,061 | 0 | 0.000% | 15061 15061 15061 (0.6 s; others 0 in 1) | 15061 15061 15061 (0.6 s; others 0 in 1) |  |
| `connect-tunnel` | 20,515 | 20,509 | -6 | -0.029% | 20542 20512 20515 (2.1 s; others 131246 in 1; serving + others per window; warm/count watch frees: 20410308 + 131236; 240/1000, 20380495 + 131236; 240/1000, 20383611 + 131246; 240/1000) | 20521 20505 20509 (2.0 s; others 131236 in 1; serving + others per window; warm/count watch frees: 20389964 + 131236; 240/1000, 20374138 + 131236; 240/1000, 20378159 + 131236; 240/1000) |  |
| `connect-portless` | 20,678 | 20,681 | +3 | +0.015% | 20703 20671 20678 (2.0 s; others 131246 in 1; serving + others per window; warm/count watch frees: 20571353 + 131236; 240/1000, 20539996 + 131246; 240/1000, 20546269 + 131237; 240/1000) | 20697 20681 20678 (2.0 s; others 131237 in 1; serving + others per window; warm/count watch frees: 20565939 + 131235; 240/1000, 20549483 + 131236; 240/1000, 20546282 + 131237; 240/1000) |  |
| `empty-leading-lines` | 14,648 | 14,649 | +1 | +0.007% | 14656 14648 14647 (4.1 s; others 136818 in 1; serving + others per window; warm/count watch frees: 14525321 + 130914; 240/1000, 14517352 + 130900; 240/1000, 14509851 + 136818; 240/1000) | 14667 14647 14649 (4.2 s; others 136818 in 1; serving + others per window; warm/count watch frees: 14536070 + 130913; 240/1000, 14516394 + 130987; 240/1000, 14512414 + 136818; 240/1000) |  |
| `long-method-head` | 22,348 | 22,341 | -7 | -0.031% | 22362 22348 22339 (4.1 s; others 130001 in 1; serving + others per window; warm/count watch frees: 22231615 + 130001; 240/1000, 22218754 + 128935; 240/1000, 22210240 + 129089; 240/1000) | 22362 22341 22335 (4.0 s; others 129958 in 1; serving + others per window; warm/count watch frees: 22231559 + 129958; 240/1000, 22211959 + 129171; 240/1000, 22206197 + 129132; 240/1000) |  |
| `short-method-head` | 15,397 | 15,398 | +1 | +0.006% | 15400 15397 15397 (4.1 s; others 129178 in 1; serving + others per window; warm/count watch frees: 15270403 + 129178; 240/1000, 15268582 + 128892; 240/1000, 15268241 + 128935; 240/1000) | 15415 15398 15396 (4.1 s; others 130044 in 1; serving + others per window; warm/count watch frees: 15284641 + 130044; 240/1000, 15269210 + 129171; 240/1000, 15267026 + 129089; 240/1000) |  |
| `post-long-many-fields` (per connection) | 45,127 | 45,124 | -3 | -0.007% | 45139 45126 45127 (5.2 s; others 153297 in 1; serving + others per window; warm/count watch frees: 44986127 + 153291; 240/1000, 44973438 + 153009; 240/1000, 44973449 + 153297; 240/1000) | 45112 45141 45124 (5.1 s; others 153293 in 1; serving + others per window; warm/count watch frees: 44959081 + 153293; 240/1000, 44987296 + 153247; 240/1000, 44970488 + 153284; 240/1000) |  |
| `post-long-method-byte` (per connection) | 45,123 | 45,117 | -6 | -0.013% | 45146 45111 45123 (5.0 s; others 153327 in 1; serving + others per window; warm/count watch frees: 44993072 + 153050; 240/1000, 44958104 + 153327; 240/1000, 44970014 + 153045; 240/1000) | 45113 45152 45117 (5.1 s; others 153333 in 1; serving + others per window; warm/count watch frees: 44960244 + 153044; 240/1000, 44998805 + 153088; 240/1000, 44963581 + 153333; 240/1000) |  |
| `many-request-fields` | 32,461 | 32,458 | -3 | -0.009% | 32465 32461 32452 (4.1 s; others 137067 in 1; serving + others per window; warm/count watch frees: 32334493 + 130870; 240/1000, 32323978 + 137067; 240/1000, 32321474 + 130986; 240/1000) | 32458 32448 32467 (4.1 s; others 137023 in 1; serving + others per window; warm/count watch frees: 32326870 + 130870; 240/1000, 32317501 + 130987; 240/1000, 32330342 + 137023; 240/1000) |  |
| `unstaged-any-long-split` | 31,372 | 31,372 | 0 | 0.000% | 31372 31372 31372 (3.8 s; others 972 in 1) | 31372 31372 31372 (3.8 s; others 972 in 1) |  |
| `close` | 23,127 | 23,133 | +6 | +0.026% | 23159 23127 23127 (2.0 s; others 137488 in 1; serving + others per window; warm/count watch frees: 23021864 + 137488; 240/1000, 22989102 + 137479; 240/1000, 22989093 + 137479; 240/1000) | 23137 23123 23133 (1.8 s; others 131281 in 1; serving + others per window; warm/count watch frees: 23005343 + 131280; 240/1000, 22992151 + 131281; 240/1000, 23001601 + 131281; 240/1000) |  |
| `switch` | 37,213 | 37,197 | -16 | -0.043% | 37231 37200 37213 (2.0 s; others 138276 in 1; serving + others per window; warm/count watch frees: 37092873 + 138276; 240/1000, 37061263 + 138267; 240/1000, 37074690 + 138267; 240/1000) | 37213 37195 37197 (2.0 s; others 138277 in 1; serving + others per window; warm/count watch frees: 37074719 + 138267; 240/1000, 37056471 + 138267; 240/1000, 37058940 + 138277; 240/1000) |  |
| `get-log` | 15,185 | 15,184 | -1 | -0.007% | 15185 15185 15185 (0.6 s; others 0 in 1) | 15184 15184 15184 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,042 | 13,042 | 0 | 0.000% | 13042 13042 13042 (0.6 s; others 0 in 1) | 13042 13042 13042 (0.7 s; others 0 in 1) |  |
| `post-own` | 11,429 | 11,430 | +1 | +0.009% | 11429 11429 11429 (0.6 s; others 0 in 1) | 11429 11430 11430 (0.6 s; others 0 in 1) |  |
| `unstaged-own` | 9,913 | 9,912 | -1 | -0.010% | 9913 9913 9912 (0.7 s; others 0 in 1) | 9912 9912 9912 (0.6 s; others 0 in 1) |  |
| `pipeline-own` | 8,630 | 8,630 | 0 | 0.000% | 8630 8630 8630 (0.7 s; others 0 in 1) | 8630 8630 8630 (0.7 s; others 0 in 1) |  |
| `get-browser-own` | 19,575 | 19,576 | +1 | +0.005% | 19575 19575 19575 (0.6 s; others 0 in 1) | 19575 19576 19576 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 205,792 | 205,825 | +33 | +0.016% | 205792 205792 205793 (0.9 s; others 0 in 1) | 205824 205825 205825 (0.9 s; others 0 in 1) |  |
| `unstaged-any-long-own` | 22,928 | 22,928 | 0 | 0.000% | 22927 22928 22928 (0.6 s; others 0 in 1) | 22928 22928 22927 (0.5 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,372 | 31,372 | 0 | 0.000% | 31372 31372 31372 (3.9 s; others 972 in 1) | 31372 31371 31372 (3.7 s; others 972 in 1) |  |
| `post-chunked-own` | 20,598 | 20,596 | -2 | -0.010% | 20598 20598 20598 (0.5 s; others 0 in 1) | 20596 20596 20596 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 47,384 | 47,381 | -3 | -0.006% | 47384 47384 47383 (0.8 s; others 0 in 1) | 47381 47381 47381 (0.8 s; others 0 in 1) |  |
| `close-own` | 23,137 | 23,123 | -14 | -0.061% | 23142 23137 23134 (2.0 s; others 137488 in 1; serving + others per window; warm/count watch frees: 23004878 + 137488; 240/1000, 23000117 + 137345; 240/1000, 22996955 + 137345; 240/1000) | 23138 23123 23123 (2.0 s; others 131290 in 1; serving + others per window; warm/count watch frees: 23006901 + 131290; 240/1000, 22991277 + 131281; 240/1000, 22991225 + 131281; 240/1000) |  |
| `switch-own` | 37,202 | 37,208 | +6 | +0.016% | 37261 37202 37194 (2.0 s; others 138277 in 1; serving + others per window; warm/count watch frees: 37122654 + 138266; 240/1000, 37063533 + 138267; 240/1000, 37055818 + 138277; 240/1000) | 37220 37208 37199 (1.9 s; others 138267 in 1; serving + others per window; warm/count watch frees: 37081907 + 138266; 240/1000, 37069287 + 138267; 240/1000, 37060539 + 138267; 240/1000) |  |
| `get-10-own` | 15,085 | 15,085 | 0 | 0.000% | 15085 15085 15085 (0.7 s; others 0 in 1) | 15085 15085 15084 (0.6 s; others 0 in 1) |  |
| `options-star-own` | 15,061 | 15,061 | 0 | 0.000% | 15061 15061 15061 (0.7 s; others 0 in 1) | 15061 15061 15061 (0.6 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,509 | 20,519 | +10 | +0.049% | 20515 20509 20509 (2.0 s; others 131246 in 1; serving + others per window; warm/count watch frees: 20383648 + 131236; 240/1000, 20377319 + 131246; 240/1000, 20378173 + 131236; 240/1000) | 20528 20519 20509 (2.1 s; others 131246 in 1; serving + others per window; warm/count watch frees: 20397085 + 131246; 240/1000, 20387408 + 131246; 240/1000, 20377271 + 131237; 240/1000) |  |
| `connect-portless-own` | 20,682 | 20,685 | +3 | +0.015% | 20705 20681 20682 (2.1 s; others 131245 in 1; serving + others per window; warm/count watch frees: 20573864 + 131245; 240/1000, 20549428 + 131236; 240/1000, 20550273 + 131236; 240/1000) | 20711 20681 20685 (2.1 s; others 131246 in 1; serving + others per window; warm/count watch frees: 20580128 + 131246; 240/1000, 20550172 + 131246; 240/1000, 20554063 + 131246; 240/1000) |  |
| `empty-leading-lines-own` | 14,648 | 14,654 | +6 | +0.041% | 14648 14646 14652 (4.2 s; others 136775 in 1; serving + others per window; warm/count watch frees: 14516749 + 130913; 240/1000, 14515273 + 130987; 240/1000, 14515111 + 136775; 240/1000) | 14655 14654 14652 (4.1 s; others 130944 in 1; serving + others per window; warm/count watch frees: 14524605 + 130827; 240/1000, 14522689 + 130944; 240/1000, 14521519 + 130944; 240/1000) |  |
| `long-method-head-own` | 22,348 | 22,360 | +12 | +0.054% | 22353 22348 22339 (4.1 s; others 129131 in 1; serving + others per window; warm/count watch frees: 22223936 + 129131; 240/1000, 22218808 + 129089; 240/1000, 22209929 + 128978; 240/1000) | 22360 22360 22348 (4.5 s; others 129291 in 1; serving + others per window; warm/count watch frees: 22231031 + 129177; 240/1000, 22231177 + 129291; 240/1000, 22218536 + 128978; 240/1000) |  |
| `short-method-head-own` | 15,405 | 15,406 | +1 | +0.006% | 15411 15405 15394 (4.0 s; others 129132 in 1; serving + others per window; warm/count watch frees: 15281724 + 129131; 240/1000, 15275773 + 129131; 240/1000, 15264726 + 129132; 240/1000) | 15420 15403 15406 (4.1 s; others 130044 in 1; serving + others per window; warm/count watch frees: 15289776 + 130044; 240/1000, 15273793 + 129175; 240/1000, 15277515 + 128892; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 45,121 | 45,130 | +9 | +0.020% | 45121 45142 45114 (5.2 s; others 153339 in 1; serving + others per window; warm/count watch frees: 44967624 + 153283; 240/1000, 44988408 + 153339; 240/1000, 44960374 + 153284; 240/1000) | 45130 45136 45102 (5.0 s; others 153125 in 1; serving + others per window; warm/count watch frees: 44976845 + 153089; 240/1000, 44982446 + 153095; 240/1000, 44948889 + 153125; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 45,131 | 45,151 | +20 | +0.044% | 45112 45139 45131 (5.2 s; others 153285 in 1; serving + others per window; warm/count watch frees: 44958578 + 153046; 240/1000, 44985893 + 153129; 240/1000, 44977487 + 153285; 240/1000) | 45227 45151 45121 (6.0 s; others 154575 in 1; serving + others per window; warm/count watch frees: 45072920 + 154575; 240/1000, 44997807 + 153291; 240/1000, 44968123 + 153327; 240/1000) |  |
| `many-request-fields-own` | 32,458 | 32,468 | +10 | +0.031% | 32458 32462 32451 (4.1 s; others 136819 in 1; serving + others per window; warm/count watch frees: 32326556 + 130957; 240/1000, 32325387 + 136819; 240/1000, 32320528 + 130944; 240/1000) | 32478 32468 32449 (4.1 s; others 130991 in 1; serving + others per window; warm/count watch frees: 32346643 + 130991; 240/1000, 32336817 + 130821; 240/1000, 32317690 + 130943; 240/1000) |  |
| `json-compressed-own` | 102,494 | 102,494 | 0 | 0.000% | 102494 102494 102494 (0.7 s; others 0 in 1) | 102494 102494 102494 (0.8 s; others 0 in 1) |  |
| `get-handed-own` | 13,042 | 13,042 | 0 | 0.000% | 13042 13042 13042 (0.6 s; others 0 in 1) | 13042 13042 13042 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,288 | 17,288 | 0 | 0.000% | 17288 17288 17288 (0.7 s; others 0 in 1) | 17288 17288 17288 (0.6 s; others 0 in 1) |  |
| `reset-own` | 23,475 | 23,472 | -3 | -0.013% | 23486 23475 23419 (3.1 s; others 153776 in 1; serving + others per window; warm/count watch frees: 23333131 + 153275; 240/1000, 23321894 + 153338; 240/1000, 23265013 + 153776; 240/1000) | 23278 23481 23472 (3.9 s; others 154792 in 1; serving + others per window; warm/count watch frees: 23124816 + 153105; 240/1000, 23326289 + 154792; 240/1000, 23317121 + 154792; 240/1000) |  |
| `unsendable-head-own` | 16,644 | 16,645 | +1 | +0.006% | 16651 16644 16642 (1.9 s; others 132243 in 1; serving + others per window; warm/count watch frees: 16518378 + 132243; 240/1000, 16512079 + 132233; 240/1000, 16509713 + 132233; 240/1000) | 16663 16645 16639 (1.9 s; others 132243 in 1; serving + others per window; warm/count watch frees: 16530980 + 132233; 240/1000, 16512919 + 132243; 240/1000, 16506547 + 132030; 240/1000) |  |
| `quiet-timeout-own` | 29,422 | 29,431 | +9 | +0.031% | 29433 29422 29417 (7.1 s; others 315669 in 1; serving + others per window; warm/count watch frees: 29117764 + 315669; 240/1000, 29106533 + 315597; 240/1000, 29101184 + 315614; 240/1000) | 29450 29428 29431 (7.1 s; others 318065 in 1; serving + others per window; warm/count watch frees: 29134510 + 315926; 240/1000, 29111425 + 316448; 240/1000, 29112651 + 318065; 240/1000) |  |
| `quiet-timeout-10-own` | 26,173 | 26,182 | +9 | +0.034% | 26180 26173 26173 (7.1 s; others 317894 in 1; serving + others per window; warm/count watch frees: 25863928 + 316434; 240/1000, 25854926 + 317894; 240/1000, 25857662 + 315302; 240/1000) | 26186 26182 26158 (7.1 s; others 317807 in 1; serving + others per window; warm/count watch frees: 25870093 + 315728; 240/1000, 25866808 + 315614; 240/1000, 25840094 + 317807; 240/1000) |  |
| `idle-feed-own` | 33,888 | 33,891 | +3 | +0.009% | 33888 33887 33890 (3.5 s; others 137787 in 1; serving + others per window; warm/count watch frees: 33750584 + 137693; 240/1000, 33750698 + 136778; 240/1000, 33752411 + 137787; 240/1000) | 33890 33891 33891 (3.6 s; others 137997 in 1; serving + others per window; warm/count watch frees: 33752623 + 137794; 240/1000, 33752574 + 137991; 240/1000, 33752871 + 137997; 240/1000) |  |
| `half-close-reply-own` | 28,801 | 28,784 | -17 | -0.059% | 28823 28801 28799 (2.0 s; others 132164 in 1; serving + others per window; warm/count watch frees: 28690630 + 132154; 240/1000, 28669166 + 132154; 240/1000, 28667289 + 132164; 240/1000) | 28799 28784 28782 (2.2 s; others 132164 in 1; serving + others per window; warm/count watch frees: 28667296 + 132164; 240/1000, 28651552 + 132154; 240/1000, 28650225 + 132164; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,075 | 26,076 | +1 | +0.004% | 26075 26075 26075 (task only; thread totals for context; 9.4 s; others 390722 in 1; serving + others per window; warm/count watch frees: 38521077 + 390022; 240/1000, 38477511 + 390722; 240/1000, 38479136 + 388799; 240/1000) | 26076 26076 26075 (task only; thread totals for context; 9.3 s; others 390996 in 1; serving + others per window; warm/count watch frees: 38508632 + 390996; 240/1000, 38471859 + 386945; 240/1000, 38485396 + 387935; 240/1000) |  |
| `closing-drain-own` | 26,070 | 25,982 | -88 | -0.338% | 26143 26070 25862 (2.0 s; others 137354 in 1; serving + others per window; warm/count watch frees: 26005953 + 137354; 240/1000, 25932324 + 137354; 240/1000, 25724916 + 137354; 240/1000) | 26064 25975 25982 (2.1 s; others 131290 in 1; serving + others per window; warm/count watch frees: 25932382 + 131290; 240/1000, 25843254 + 131290; 240/1000, 25851056 + 131290; 240/1000) |  |
| `body-reset-own` | 42,936 | 42,929 | -7 | -0.016% | 42936 42936 42936 (5.4 s; others 129893 in 1; serving + others per window; warm/count watch frees: 42806507 + 129893; 240/1000, 42806545 + 129850; 240/1000, 42806429 + 129850; 240/1000) | 42934 42929 42929 (5.3 s; others 128891 in 1; serving + others per window; warm/count watch frees: 42805150 + 128891; 240/1000, 42802768 + 126283; 240/1000, 42802894 + 126326; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,003 | 125,005 | +2 | +0.002% | 125051 125003 124987 (2.3 s; others 152773 in 1; serving + others per window; warm/count watch frees: 124899549 + 151736; 240/1000, 124850100 + 152730; 240/1000, 124833854 + 152773; 240/1000) | 125044 125005 124980 (2.4 s; others 152730 in 1; serving + others per window; warm/count watch frees: 124891520 + 152560; 240/1000, 124852719 + 152730; 240/1000, 124828469 + 151039; 240/1000) |  |
| `text-planned` | 9,293 | 9,292 | -1 | -0.011% | 9293 9293 9293 (0.6 s; others 0 in 1) | 9292 9293 9292 (0.6 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,953 | 9,954 | +1 | +0.010% | 9953 9953 9953 (0.7 s; others 0 in 1) | 9953 9954 9954 (0.7 s; others 0 in 1) |  |
| `words-deadline` | 11,012 | 11,012 | 0 | 0.000% | 11012 11012 11012 (0.7 s; others 0 in 1) | 11011 11012 11012 (0.6 s; others 0 in 1) |  |
| `words-compression` | 10,089 | 10,089 | 0 | 0.000% | 10089 10089 10089 (0.6 s; others 0 in 1) | 10089 10089 10089 (0.7 s; others 0 in 1) |  |
| `words-origins` | 9,292 | 9,293 | +1 | +0.011% | 9292 9292 9292 (0.7 s; others 0 in 1) | 9293 9293 9292 (0.7 s; others 0 in 1) |  |
| `words-error-pages` | 13,862 | 13,862 | 0 | 0.000% | 13862 13862 13862 (0.6 s; others 0 in 1) | 13862 13862 13862 (0.7 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,207 | 6,208 | +1 | +0.016% | 6207 6207 6207 (0.6 s; others 0 in 1) | 6207 6208 6208 (0.7 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,620 | 10,621 | +1 | +0.009% | 10620 10620 10620 (0.7 s; others 0 in 1) | 10620 10621 10621 (0.6 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,490 | 7,490 | 0 | 0.000% | 7491 7490 7490 (0.7 s; others 0 in 1) | 7488 7490 7490 (0.7 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,696 | 11,696 | 0 | 0.000% | 11696 11696 11696 (0.7 s; others 0 in 1) | 11696 11696 11696 (0.7 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,207 | 6,208 | +1 | +0.016% | 6207 6207 6207 (0.7 s; others 0 in 1) | 6207 6208 6208 (0.7 s; others 0 in 1) |  |

### Allocations per request or connection

| Case | Base | Head | Difference | Percent | Base's calls | Head's calls | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `post` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
| `post-absolute` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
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
| `json-read-host` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-curl` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-nginx` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `json-read-node` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-node-auth` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-node-apikey` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 9,000 frees | 9,000 and 9,000 frees |  |
| `json-read-browser` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-corten` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-identity` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-browser-cookie` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `json-read-api-key` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 9,000 frees | 9,000 and 9,000 frees |  |
| `json-read-wide` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 11,000 frees | 11,000 and 11,000 frees |  |
| `json-write` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `json-write-origin` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `json-write-cross-site` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees | 16,000 and 16,000 frees |  |
| `json-write-cookie` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `json-write-api-key` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `json-write-browser` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 15,000 frees | 15,000 and 15,000 frees |  |
| `json-value` | 695.00 | 695.00 | 0 in 1,000 | 0.00% | 695,000 and 689,000 frees | 695,000 and 689,000 frees |  |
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
| `post-chunked` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 8,000 frees | 11,000 and 8,000 frees |  |
| `post-chunked-extensions` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 8,000 frees | 11,000 and 8,000 frees |  |
| `get-10` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `options-star` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields` (per connection) | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte` (per connection) | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unstaged-any-long-split` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `close` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch` | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-log` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `get-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `post-own` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
| `unstaged-own` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `pipeline-own` | 4.00 | 4.00 | 0 in 1,000 | 0.00% | 4,000 and 4,000 frees | 4,000 and 4,000 frees |  |
| `get-browser-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `page-browser-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees | 17,000 and 17,000 frees |  |
| `unstaged-any-long-own` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-any-long-split-own` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `post-chunked-own` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 8,000 frees | 11,000 and 8,000 frees |  |
| `post-chunked-extensions-own` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 8,000 frees | 11,000 and 8,000 frees |  |
| `close-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch-own` | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 28,000 frees (allocations/frees: serving 29,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-10-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `options-star-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `json-compressed-own` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 6,000 frees | 11,000 and 6,000 frees |  |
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
| `text-planned` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `text-planned-cookie` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-deadline` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-compression` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-origins` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-error-pages` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |

### Memory idle connections hold

Each run's growth in allocator live bytes over its 5,000 connections, with resident growth in bytes in parentheses. Only live growth decides: a rise is allowed up to the larger of base's three span and four pages.

| Reading | Base's median | Head's median | Difference | Percent | Allowed | Base's runs | Head's runs | Rule |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,129,600) 30,698,400 (31,129,600) | 30,698,400 (31,133,696) 30,698,400 (31,133,696) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,192,832) 34,698,400 (35,188,736) 34,698,400 (35,192,832) | 34,698,400 (35,196,928) 34,698,400 (35,192,832) 34,698,400 (35,192,832) |  |
| before any byte | 21,343,072 | 21,347,168 | +4,096 | +0.02% | 16,384 | 21,347,168 (8,818,688) 21,343,072 (8,814,592) 21,343,072 (8,814,592) | 21,343,072 (8,810,496) 21,347,168 (8,814,592) 21,347,168 (8,818,688) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,133,696) 30,698,400 (31,137,792) 30,698,400 (31,137,792) | 30,698,400 (31,133,696) 30,698,400 (31,141,888) 30,698,400 (31,133,696) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,188,736) 34,698,400 (35,192,832) 34,698,400 (35,192,832) | 34,698,400 (35,192,832) 34,698,400 (35,192,832) 34,698,400 (35,192,832) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,818,688) 21,347,168 (8,826,880) 21,347,168 (8,798,208) | 21,347,168 (8,794,112) 21,343,072 (8,810,496) 21,347,168 (8,818,688) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10366976 before, 41504768 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6226 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10334208 before, 41463808 after, 31129600 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6226 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10362880 before, 41492480 after, 31129600 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10235904 before, 41369600 after, 31133696 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10186752 before, 41320448 after, 31133696 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10346496 before, 41484288 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10444800 before, 45637632 after, 35192832 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7038 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10227712 before, 45416448 after, 35188736 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10227712 before, 45420544 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10457088 before, 45654016 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10350592 before, 45543424 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10362880 before, 45555712 after, 35192832 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10317824 before, 19136512 after, 8818688 grown, in 4096-byte pages)
base, before any byte, run 2: 21343072 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10596352 before, 19410944 after, 8814592 grown, in 4096-byte pages)
base, before any byte, run 3: 21343072 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10305536 before, 19120128 after, 8814592 grown, in 4096-byte pages)
head, before any byte, run 1: 21343072 live bytes; resident 1762 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10260480 before, 19070976 after, 8810496 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9928704 before, 18743296 after, 8814592 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10416128 before, 19234816 after, 8818688 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10366976 before, 41500672 after, 31133696 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10465280 before, 41603072 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10514432 before, 41652224 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9986048 before, 41119744 after, 31133696 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10309632 before, 41451520 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10510336 before, 41644032 after, 31133696 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7038 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10035200 before, 45223936 after, 35188736 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10235904 before, 45428736 after, 35192832 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10420224 before, 45613056 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10297344 before, 45490176 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10371072 before, 45563904 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10317824 before, 45510656 after, 35192832 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10223616 before, 19042304 after, 8818688 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10342400 before, 19169280 after, 8826880 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10338304 before, 19136512 after, 8798208 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1759 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10416128 before, 19210240 after, 8794112 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21343072 live bytes; resident 1762 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10031104 before, 18841600 after, 8810496 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10420224 before, 19238912 after, 8818688 grown, in 4096-byte pages)
```
