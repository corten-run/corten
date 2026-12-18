## What a request costs: `1dc8d812a` against `5c80bf648`

**Declared measured: these counts are reported and decide nothing.** As counted they would pass. Read from the description: `Request path: measured`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,040 | 13,058 | +18 | +0.138% | 13040 13040 13040 (0.7 s; others 0 in 1) | 13058 13058 13058 (0.6 s; others 0 in 1) |  |
| `post` | 11,429 | 10,816 | -613 | -5.364% | 11429 11429 11429 (0.7 s; others 0 in 1) | 10816 10816 10816 (0.5 s; others 0 in 1) |  |
| `post-absolute` | 14,243 | 13,618 | -625 | -4.388% | 14243 14242 14243 (0.7 s; others 0 in 1) | 13618 13618 13618 (0.7 s; others 0 in 1) |  |
| `unstaged` | 9,912 | 9,930 | +18 | +0.182% | 9912 9912 9912 (0.7 s; others 0 in 1) | 9930 9930 9930 (0.7 s; others 0 in 1) |  |
| `pipeline` | 8,630 | 8,649 | +19 | +0.220% | 8630 8630 8630 (0.6 s; others 0 in 1) | 8649 8649 8649 (0.7 s; others 0 in 1) |  |
| `text` | 14,118 | 14,130 | +12 | +0.085% | 14118 14118 14118 (0.6 s; others 0 in 1) | 14130 14130 14130 (0.6 s; others 0 in 1) |  |
| `page` | 27,319 | 27,331 | +12 | +0.044% | 27319 27319 27319 (0.7 s; others 0 in 1) | 27331 27331 27331 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,494 | 19,506 | +12 | +0.062% | 19494 19494 19494 (0.7 s; others 0 in 1) | 19506 19506 19506 (0.7 s; others 0 in 1) |  |
| `page-public` | 32,001 | 32,013 | +12 | +0.037% | 32001 32001 32001 (0.6 s; others 0 in 1) | 32013 32014 32013 (0.7 s; others 0 in 1) |  |
| `prefill-f32` | 19,191 | 19,208 | +17 | +0.089% | 19191 19191 19190 (0.7 s; others 0 in 1) | 19209 19208 19208 (0.6 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,230 | 19,255 | +25 | +0.130% | 19231 19230 19230 (0.6 s; others 0 in 1) | 19254 19255 19255 (0.6 s; others 0 in 1) |  |
| `prefill-f64` | 20,054 | 20,072 | +18 | +0.090% | 20053 20054 20054 (0.7 s; others 0 in 1) | 20072 20072 20072 (0.9 s; others 0 in 1) |  |
| `get-browser` | 19,573 | 19,593 | +20 | +0.102% | 19573 19573 19573 (0.6 s; others 0 in 1) | 19593 19593 19593 (0.7 s; others 0 in 1) |  |
| `text-browser` | 22,183 | 22,196 | +13 | +0.059% | 22183 22183 22183 (0.7 s; others 0 in 1) | 22196 22196 22196 (0.7 s; others 0 in 1) |  |
| `page-browser` | 205,788 | 205,791 | +3 | +0.001% | 205788 205787 205788 (1.2 s; others 243 in 1) | 205791 205792 205791 (1.0 s; others 243 in 1) |  |
| `get-any` | 12,956 | 12,976 | +20 | +0.154% | 12956 12956 12956 (0.7 s; others 0 in 1) | 12976 12976 12976 (0.7 s; others 0 in 1) |  |
| `unstaged-any` | 9,828 | 9,848 | +20 | +0.204% | 9828 9828 9828 (0.7 s; others 0 in 1) | 9848 9848 9848 (0.7 s; others 0 in 1) |  |
| `get-any-last` | 19,746 | 19,771 | +25 | +0.127% | 19746 19746 19746 (0.6 s; others 0 in 1) | 19771 19771 19771 (0.7 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,379 | 15,402 | +23 | +0.150% | 15379 15379 15379 (0.7 s; others 0 in 1) | 15402 15402 15402 (0.7 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,973 | 9,993 | +20 | +0.201% | 9973 9973 9973 (0.6 s; others 0 in 1) | 9993 9993 9993 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,927 | 22,947 | +20 | +0.087% | 22927 22927 22927 (0.7 s; others 0 in 1) | 22947 22947 22947 (0.7 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,071 | 23,091 | +20 | +0.087% | 23071 23071 23072 (0.7 s; others 0 in 1) | 23092 23091 23091 (0.8 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,836 | 9,856 | +20 | +0.203% | 9836 9836 9836 (0.7 s; others 0 in 1) | 9856 9856 9856 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,976 | 9,994 | +18 | +0.180% | 9976 9976 9976 (0.7 s; others 0 in 1) | 9994 9994 9994 (0.7 s; others 0 in 1) |  |
| `unstaged-fields` | 12,017 | 12,039 | +22 | +0.183% | 12017 12017 12017 (0.6 s; others 0 in 1) | 12039 12039 12039 (0.7 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,288 | 9,306 | +18 | +0.194% | 9289 9288 9288 (0.6 s; others 0 in 1) | 9306 9306 9306 (0.7 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,007 | 8,026 | +19 | +0.237% | 8007 8007 8007 (0.7 s; others 0 in 1) | 8026 8026 8027 (0.5 s; others 0 in 1) |  |
| `media` | 14,009 | 14,021 | +12 | +0.086% | 14009 14009 14009 (0.6 s; others 0 in 1) | 14021 14021 14022 (0.7 s; others 0 in 1) |  |
| `media-stream` | 16,332 | 16,350 | +18 | +0.110% | 16332 16332 16332 (0.8 s; others 0 in 1) | 16350 16351 16350 (0.8 s; others 0 in 1) |  |
| `json` | 14,372 | 14,384 | +12 | +0.083% | 14372 14373 14372 (0.8 s; others 0 in 1) | 14384 14384 14384 (0.6 s; others 0 in 1) |  |
| `json-prose` | 20,652 | 20,664 | +12 | +0.058% | 20655 20652 20652 (0.7 s; others 0 in 1) | 20664 20664 20664 (0.7 s; others 0 in 1) |  |
| `json-read-host` | 8,886 | 8,773 | -113 | -1.272% | 8886 8886 8886 (0.7 s; others 0 in 1) | 8773 8773 8773 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 10,381 | 9,618 | -763 | -7.350% | 10381 10381 10381 (0.6 s; others 0 in 1) | 9618 9618 9618 (0.7 s; others 0 in 1) |  |
| `json-read-nginx` | 11,551 | 10,364 | -1,187 | -10.276% | 11551 11551 11551 (0.7 s; others 0 in 1) | 10364 10364 10364 (0.7 s; others 0 in 1) |  |
| `json-read-node` | 13,750 | 11,600 | -2,150 | -15.636% | 13750 13750 13750 (0.7 s; others 0 in 1) | 11600 11600 11600 (0.6 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,729 | 12,170 | -2,559 | -17.374% | 14729 14729 14729 (0.7 s; others 0 in 1) | 12170 12170 12170 (0.6 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,562 | 18,605 | +43 | +0.232% | 18562 18562 18562 (0.5 s; others 0 in 1) | 18605 18605 18605 (0.6 s; others 0 in 1) |  |
| `json-read-browser` | 16,768 | 13,219 | -3,549 | -21.165% | 16768 16768 16768 (0.5 s; others 0 in 1) | 13219 13219 13219 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 16,815 | 13,260 | -3,555 | -21.142% | 16815 16815 16815 (0.7 s; others 0 in 1) | 13260 13260 13260 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 16,352 | 12,989 | -3,363 | -20.566% | 16352 16352 16352 (0.6 s; others 0 in 1) | 12989 12989 12989 (0.7 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 17,397 | 13,580 | -3,817 | -21.941% | 17397 17397 17397 (0.6 s; others 0 in 1) | 13580 13580 13580 (0.6 s; others 0 in 1) |  |
| `json-read-api-key` | 14,527 | 14,549 | +22 | +0.151% | 14527 14527 14527 (0.6 s; others 0 in 1) | 14549 14549 14549 (0.7 s; others 0 in 1) |  |
| `json-read-wide` | 21,131 | 16,020 | -5,111 | -24.187% | 21131 21131 21131 (0.6 s; others 0 in 1) | 16020 16020 16020 (0.7 s; others 0 in 1) |  |
| `json-write` | 11,415 | 11,199 | -216 | -1.892% | 11415 11415 11415 (0.6 s; others 0 in 1) | 11199 11199 11199 (0.7 s; others 0 in 1) |  |
| `json-write-origin` | 13,971 | 13,614 | -357 | -2.555% | 13971 13971 13971 (0.6 s; others 0 in 1) | 13614 13614 13614 (0.6 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,493 | 18,798 | -695 | -3.565% | 19493 19493 19493 (0.7 s; others 0 in 1) | 18798 18798 18798 (0.7 s; others 0 in 1) |  |
| `json-write-cookie` | 12,075 | 11,539 | -536 | -4.439% | 12075 12075 12075 (0.7 s; others 0 in 1) | 11539 11539 11539 (0.7 s; others 0 in 1) |  |
| `json-write-api-key` | 17,497 | 17,519 | +22 | +0.126% | 17497 17497 17497 (0.7 s; others 0 in 1) | 17519 17519 17519 (0.6 s; others 0 in 1) |  |
| `json-write-browser` | 25,092 | 25,108 | +16 | +0.064% | 25092 25092 25092 (0.7 s; others 0 in 1) | 25108 25108 25108 (0.7 s; others 0 in 1) |  |
| `json-value` | 418,044 | 417,801 | -243 | -0.058% | 418045 418044 418044 (1.7 s; others 236 in 1) | 417779 417801 417828 (3.3 s; others 715 in 1) |  |
| `post-fields` | 17,273 | 17,295 | +22 | +0.127% | 17273 17273 17273 (0.8 s; others 0 in 1) | 17295 17295 17295 (0.6 s; others 0 in 1) |  |
| `post-api-key` | 17,529 | 17,543 | +14 | +0.080% | 17529 17529 17529 (0.7 s; others 0 in 1) | 17543 17543 17543 (0.6 s; others 0 in 1) |  |
| `post-coding` | 17,128 | 17,145 | +17 | +0.099% | 17128 17128 17128 (0.6 s; others 0 in 1) | 17144 17145 17145 (0.6 s; others 0 in 1) |  |
| `cookie-path` | 18,013 | 18,032 | +19 | +0.105% | 18013 18013 18013 (0.6 s; others 0 in 1) | 18031 18032 18032 (0.7 s; others 0 in 1) |  |
| `redirect-target` | 19,961 | 19,970 | +9 | +0.045% | 19961 19961 19961 (0.5 s; others 0 in 1) | 19970 19970 19970 (0.7 s; others 0 in 1) |  |
| `rebuilt-json` | 15,040 | 15,051 | +11 | +0.073% | 15040 15040 15040 (0.6 s; others 0 in 1) | 15051 15051 15051 (0.7 s; others 0 in 1) |  |
| `static-get` | 19,826 | 19,831 | +5 | +0.025% | 19826 19826 19826 (0.7 s; others 0 in 1) | 19831 19831 19831 (0.6 s; others 0 in 1) |  |
| `static-range` | 21,090 | 21,092 | +2 | +0.009% | 21090 21090 21090 (0.7 s; others 0 in 1) | 21092 21092 21092 (0.6 s; others 0 in 1) |  |
| `static-match-range` | 22,501 | 22,500 | -1 | -0.004% | 22501 22501 22501 (0.7 s; others 0 in 1) | 22500 22500 22500 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,527 | 22,526 | -1 | -0.004% | 22527 22527 22527 (0.7 s; others 0 in 1) | 22526 22526 22526 (0.6 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,680 | 22,681 | +1 | +0.004% | 22680 22680 22680 (0.6 s; others 0 in 1) | 22681 22681 22681 (0.8 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,245 | 23,243 | -2 | -0.009% | 23245 23245 23244 (0.7 s; others 0 in 1) | 23243 23243 23243 (0.7 s; others 0 in 1) |  |
| `static-304-identity` | 18,406 | 18,408 | +2 | +0.011% | 18406 18406 18409 (0.7 s; others 0 in 1) | 18408 18408 18408 (0.7 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,020 | 19,024 | +4 | +0.021% | 19020 19020 19023 (0.7 s; others 0 in 1) | 19023 19024 19024 (0.6 s; others 0 in 1) |  |
| `static-304-zstd` | 20,182 | 20,189 | +7 | +0.035% | 20183 20182 20182 (0.7 s; others 0 in 1) | 20189 20189 20189 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,189 | 22,196 | +7 | +0.032% | 22189 22189 22189 (0.7 s; others 0 in 1) | 22196 22196 22196 (0.7 s; others 0 in 1) |  |
| `screen-json` | 18,704 | 18,713 | +9 | +0.048% | 18704 18704 18704 (0.6 s; others 0 in 1) | 18713 18713 18713 (0.7 s; others 0 in 1) |  |
| `post-chunked` | 20,596 | 19,754 | -842 | -4.088% | 20596 20596 20596 (0.6 s; others 0 in 1) | 19754 19754 19754 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 47,381 | 46,548 | -833 | -1.758% | 47382 47381 47381 (0.8 s; others 0 in 1) | 46547 46548 46548 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,083 | 15,115 | +32 | +0.212% | 15083 15083 15083 (0.7 s; others 0 in 1) | 15115 15115 15114 (0.6 s; others 0 in 1) |  |
| `options-star` | 15,064 | 15,070 | +6 | +0.040% | 15064 15064 15064 (0.6 s; others 0 in 1) | 15070 15070 15070 (0.7 s; others 0 in 1) |  |
| `connect-tunnel` | 20,514 | 20,437 | -77 | -0.375% | 20532 20514 20507 (2.0 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20403168 + 128629; 240/1000, 20383997 + 130302; 240/1000, 20377919 + 128630; 240/1000) | 20445 20437 20423 (2.0 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20315124 + 130302; 240/1000, 20307103 + 130291; 240/1000, 20293100 + 130292; 240/1000) |  |
| `connect-portless` | 20,678 | 20,596 | -82 | -0.397% | 20705 20675 20678 (2.0 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20576698 + 128628; 240/1000, 20546285 + 128630; 240/1000, 20547548 + 130291; 240/1000) | 20610 20595 20596 (2.0 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20479973 + 130301; 240/1000, 20464978 + 130302; 240/1000, 20465822 + 130302; 240/1000) |  |
| `empty-leading-lines` | 14,673 | 14,674 | +1 | +0.007% | 14673 14675 14655 (4.3 s; others 137834 in 1; serving + others per window; warm/count watch frees: 14535241 + 137834; 240/1000, 14538719 + 136726; 240/1000, 14519481 + 135869; 240/1000) | 14674 14682 14672 (4.2 s; others 137751 in 1; serving + others per window; warm/count watch frees: 14543666 + 130768; 240/1000, 14544443 + 137751; 240/1000, 14534456 + 137546; 240/1000) |  |
| `long-method-head` | 22,349 | 22,364 | +15 | +0.067% | 22409 22349 22344 (5.0 s; others 128405 in 1; serving + others per window; warm/count watch frees: 22281044 + 128405; 240/1000, 22220621 + 128197; 240/1000, 22215862 + 128233; 240/1000) | 22364 22371 22361 (4.2 s; others 129765 in 1; serving + others per window; warm/count watch frees: 22235860 + 128190; 240/1000, 22241009 + 129765; 240/1000, 22230764 + 129765; 240/1000) |  |
| `short-method-head` | 15,405 | 15,411 | +6 | +0.039% | 15405 15409 15398 (4.2 s; others 129765 in 1; serving + others per window; warm/count watch frees: 15276669 + 128190; 240/1000, 15279299 + 129751; 240/1000, 15268374 + 129765; 240/1000) | 15426 15409 15411 (4.0 s; others 128235 in 1; serving + others per window; warm/count watch frees: 15298146 + 128235; 240/1000, 15281159 + 128233; 240/1000, 15283145 + 128147; 240/1000) |  |
| `post-long-many-fields` (per connection) | 45,140 | 45,173 | +33 | +0.073% | 45161 45140 45111 (5.1 s; others 153287 in 1; serving + others per window; warm/count watch frees: 45008173 + 153287; 240/1000, 44986707 + 153043; 240/1000, 44957812 + 153086; 240/1000) | 45185 45173 45141 (5.1 s; others 153295 in 1; serving + others per window; warm/count watch frees: 45031803 + 153043; 240/1000, 45019952 + 153295; 240/1000, 44987725 + 153048; 240/1000) |  |
| `post-long-method-byte` (per connection) | 45,130 | 45,191 | +61 | +0.135% | 45130 45138 45121 (5.2 s; others 153208 in 1; serving + others per window; warm/count watch frees: 44977295 + 153041; 240/1000, 44984630 + 153136; 240/1000, 44967462 + 153208; 240/1000) | 45191 45216 45169 (5.2 s; others 153281 in 1; serving + others per window; warm/count watch frees: 45037900 + 153281; 240/1000, 45062792 + 153050; 240/1000, 45027993 + 141176; 240/1000) |  |
| `many-request-fields` | 32,460 | 32,473 | +13 | +0.040% | 32460 32454 32461 (4.1 s; others 137631 in 1; serving + others per window; warm/count watch frees: 32329488 + 130729; 240/1000, 32323458 + 130725; 240/1000, 32323429 + 137631; 240/1000) | 32484 32473 32469 (4.1 s; others 130771 in 1; serving + others per window; warm/count watch frees: 32352915 + 130771; 240/1000, 32342313 + 130767; 240/1000, 32337861 + 130725; 240/1000) |  |
| `unstaged-any-long-split` | 31,372 | 31,408 | +36 | +0.115% | 31372 31372 31372 (3.9 s; others 972 in 1) | 31408 31408 31408 (3.9 s; others 972 in 1) |  |
| `close` | 23,129 | 23,028 | -101 | -0.437% | 23138 23129 23126 (2.0 s; others 130336 in 1; serving + others per window; warm/count watch frees: 23007996 + 130336; 240/1000, 22998588 + 130336; 240/1000, 22995402 + 130336; 240/1000) | 23036 23026 23028 (1.9 s; others 130336 in 1; serving + others per window; warm/count watch frees: 22905963 + 130336; 240/1000, 22895620 + 130336; 240/1000, 22897899 + 130335; 240/1000) |  |
| `switch` | 37,191 | 37,159 | -32 | -0.086% | 37219 37191 37191 (2.0 s; others 136460 in 1; serving + others per window; warm/count watch frees: 37082346 + 136449; 240/1000, 37054969 + 136460; 240/1000, 37054141 + 136450; 240/1000) | 37182 37146 37159 (2.0 s; others 136450 in 1; serving + others per window; warm/count watch frees: 37046024 + 136449; 240/1000, 37010035 + 136450; 240/1000, 37022604 + 136450; 240/1000) |  |
| `get-log` | 15,184 | 15,195 | +11 | +0.072% | 15184 15184 15184 (0.6 s; others 0 in 1) | 15195 15195 15195 (0.7 s; others 0 in 1) |  |
| `get-own` | 13,040 | 13,058 | +18 | +0.138% | 13040 13040 13040 (0.7 s; others 0 in 1) | 13058 13058 13058 (0.6 s; others 0 in 1) |  |
| `post-own` | 11,429 | 10,816 | -613 | -5.364% | 11429 11429 11429 (0.7 s; others 0 in 1) | 10816 10816 10816 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,912 | 9,931 | +19 | +0.192% | 9912 9912 9912 (0.7 s; others 0 in 1) | 9931 9931 9931 (0.6 s; others 0 in 1) |  |
| `pipeline-own` | 8,630 | 8,649 | +19 | +0.220% | 8631 8630 8630 (0.7 s; others 0 in 1) | 8650 8649 8649 (0.7 s; others 0 in 1) |  |
| `get-browser-own` | 19,574 | 19,593 | +19 | +0.097% | 19574 19574 19573 (0.7 s; others 0 in 1) | 19593 19593 19593 (0.7 s; others 0 in 1) |  |
| `page-browser-own` | 205,788 | 205,792 | +4 | +0.002% | 205788 205788 205788 (1.0 s; others 243 in 1) | 205791 205792 205792 (1.0 s; others 243 in 1) |  |
| `unstaged-any-long-own` | 22,927 | 22,947 | +20 | +0.087% | 22927 22927 22927 (0.6 s; others 0 in 1) | 22947 22947 22947 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,372 | 31,408 | +36 | +0.115% | 31372 31372 31372 (3.9 s; others 972 in 1) | 31408 31408 31408 (3.8 s; others 972 in 1) |  |
| `post-chunked-own` | 20,596 | 19,755 | -841 | -4.083% | 20596 20596 20596 (0.6 s; others 0 in 1) | 19755 19755 19755 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 47,382 | 46,547 | -835 | -1.762% | 47383 47382 47382 (0.8 s; others 0 in 1) | 46547 46547 46547 (0.8 s; others 0 in 1) |  |
| `close-own` | 23,129 | 23,042 | -87 | -0.376% | 23139 23129 23119 (2.0 s; others 136399 in 1; serving + others per window; warm/count watch frees: 23009038 + 130346; 240/1000, 22992641 + 136399; 240/1000, 22989058 + 130335; 240/1000) | 23042 23032 23060 (2.0 s; others 130337 in 1; serving + others per window; warm/count watch frees: 22911327 + 130336; 240/1000, 22901928 + 130337; 240/1000, 22929861 + 130335; 240/1000) |  |
| `switch-own` | 37,206 | 37,151 | -55 | -0.148% | 37209 37206 37191 (2.1 s; others 136460 in 1; serving + others per window; warm/count watch frees: 37072202 + 136459; 240/1000, 37069060 + 136460; 240/1000, 37054962 + 136460; 240/1000) | 37186 37151 37149 (2.1 s; others 136460 in 1; serving + others per window; warm/count watch frees: 37049127 + 136459; 240/1000, 37014600 + 136460; 240/1000, 37012268 + 136450; 240/1000) |  |
| `get-10-own` | 15,083 | 15,114 | +31 | +0.206% | 15083 15083 15083 (0.7 s; others 0 in 1) | 15114 15114 15114 (0.7 s; others 0 in 1) |  |
| `options-star-own` | 15,064 | 15,070 | +6 | +0.040% | 15064 15064 15064 (0.6 s; others 0 in 1) | 15070 15070 15070 (0.7 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,510 | 20,439 | -71 | -0.346% | 20525 20506 20510 (2.0 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20396712 + 128619; 240/1000, 20375353 + 130302; 240/1000, 20381099 + 128620; 240/1000) | 20450 20439 20429 (2.0 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20319739 + 130292; 240/1000, 20308817 + 130302; 240/1000, 20299116 + 130293; 240/1000) |  |
| `connect-portless-own` | 20,679 | 20,596 | -83 | -0.401% | 20695 20679 20678 (2.1 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20565929 + 128629; 240/1000, 20550157 + 128619; 240/1000, 20547356 + 130302; 240/1000) | 20611 20581 20596 (1.9 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20480707 + 130302; 240/1000, 20450915 + 130292; 240/1000, 20465752 + 130293; 240/1000) |  |
| `empty-leading-lines-own` | 14,655 | 14,670 | +15 | +0.102% | 14655 14657 14650 (4.1 s; others 130729 in 1; serving + others per window; warm/count watch frees: 14523920 + 130729; 240/1000, 14526136 + 130682; 240/1000, 14518887 + 130682; 240/1000) | 14683 14665 14670 (4.0 s; others 130788 in 1; serving + others per window; warm/count watch frees: 14552456 + 130773; 240/1000, 14533741 + 130788; 240/1000, 14538940 + 130699; 240/1000) |  |
| `long-method-head-own` | 22,339 | 22,354 | +15 | +0.067% | 22356 22339 22339 (4.1 s; others 129722 in 1; serving + others per window; warm/count watch frees: 22227477 + 128235; 240/1000, 22211179 + 128146; 240/1000, 22209195 + 129722; 240/1000) | 22367 22354 22350 (4.1 s; others 129722 in 1; serving + others per window; warm/count watch frees: 22239331 + 128149; 240/1000, 22224651 + 129679; 240/1000, 22220284 + 129722; 240/1000) |  |
| `short-method-head-own` | 15,408 | 15,410 | +2 | +0.013% | 15408 15410 15398 (4.2 s; others 129722 in 1; serving + others per window; warm/count watch frees: 15279982 + 128189; 240/1000, 15280291 + 129722; 240/1000, 15269567 + 128190; 240/1000) | 15423 15410 15405 (4.1 s; others 128232 in 1; serving + others per window; warm/count watch frees: 15295094 + 128190; 240/1000, 15281530 + 128146; 240/1000, 15276972 + 128232; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 45,126 | 45,183 | +57 | +0.126% | 45126 45139 45119 (5.0 s; others 153129 in 1; serving + others per window; warm/count watch frees: 44972969 + 153050; 240/1000, 44985640 + 153129; 240/1000, 44965484 + 153085; 240/1000) | 45204 45169 45183 (5.2 s; others 153316 in 1; serving + others per window; warm/count watch frees: 45050240 + 153288; 240/1000, 45015565 + 153316; 240/1000, 45029652 + 153043; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 45,129 | 45,184 | +55 | +0.122% | 45154 45123 45129 (5.2 s; others 153325 in 1; serving + others per window; warm/count watch frees: 45000892 + 153087; 240/1000, 44970063 + 153295; 240/1000, 44975805 + 153325; 240/1000) | 45205 45184 45180 (5.1 s; others 153324 in 1; serving + others per window; warm/count watch frees: 45052063 + 153281; 240/1000, 45031105 + 153128; 240/1000, 45026614 + 153324; 240/1000) |  |
| `many-request-fields-own` | 32,454 | 32,478 | +24 | +0.074% | 32457 32454 32453 (4.0 s; others 130729 in 1; serving + others per window; warm/count watch frees: 32326531 + 130729; 240/1000, 32323775 + 130683; 240/1000, 32322794 + 130682; 240/1000) | 32478 32470 32484 (4.1 s; others 137838 in 1; serving + others per window; warm/count watch frees: 32346894 + 130773; 240/1000, 32332811 + 137589; 240/1000, 32346103 + 137838; 240/1000) |  |
| `json-compressed-own` | 102,494 | 101,981 | -513 | -0.501% | 102494 102494 102494 (0.8 s; others 0 in 1) | 101981 101981 101981 (0.8 s; others 0 in 1) |  |
| `get-handed-own` | 13,040 | 13,058 | +18 | +0.138% | 13040 13040 13040 (0.7 s; others 0 in 1) | 13058 13058 13058 (0.6 s; others 0 in 1) |  |
| `get-10-log-own` | 17,289 | 17,313 | +24 | +0.139% | 17289 17289 17289 (0.7 s; others 0 in 1) | 17313 17313 17313 (0.7 s; others 0 in 1) |  |
| `reset-own` | 23,478 | 23,480 | +2 | +0.009% | 23478 23481 23432 (3.1 s; others 152923 in 1; serving + others per window; warm/count watch frees: 23325770 + 152062; 240/1000, 23329688 + 151524; 240/1000, 23279201 + 152923; 240/1000) | 23435 23504 23480 (3.0 s; others 152918 in 1; serving + others per window; warm/count watch frees: 23282482 + 152918; 240/1000, 23351503 + 152098; 240/1000, 23327283 + 152906; 240/1000) |  |
| `unsendable-head-own` | 16,644 | 16,683 | +39 | +0.234% | 16665 16638 16644 (1.9 s; others 130414 in 1; serving + others per window; warm/count watch frees: 16534869 + 130414; 240/1000, 16508048 + 130211; 240/1000, 16513509 + 130413; 240/1000) | 16686 16665 16683 (2.0 s; others 130414 in 1; serving + others per window; warm/count watch frees: 16555473 + 130414; 240/1000, 16534931 + 130413; 240/1000, 16552319 + 130413; 240/1000) |  |
| `quiet-timeout-own` | 29,422 | 29,424 | +2 | +0.007% | 29431 29422 29415 (7.1 s; others 310518 in 1; serving + others per window; warm/count watch frees: 29120585 + 310518; 240/1000, 29114337 + 307957; 240/1000, 29107942 + 306645; 240/1000) | 29454 29424 29420 (7.2 s; others 311173 in 1; serving + others per window; warm/count watch frees: 29144926 + 309525; 240/1000, 29115846 + 308146; 240/1000, 29108634 + 311173; 240/1000) |  |
| `quiet-timeout-10-own` | 26,172 | 26,209 | +37 | +0.141% | 26176 26172 26165 (7.2 s; others 310651 in 1; serving + others per window; warm/count watch frees: 25865852 + 310108; 240/1000, 25861443 + 310651; 240/1000, 25856295 + 308949; 240/1000) | 26225 26209 26195 (7.2 s; others 308448 in 1; serving + others per window; warm/count watch frees: 25916540 + 308448; 240/1000, 25900769 + 307810; 240/1000, 25887816 + 307341; 240/1000) |  |
| `idle-feed-own` | 33,886 | 33,911 | +25 | +0.074% | 33884 33886 33886 (3.4 s; others 136796 in 1; serving + others per window; warm/count watch frees: 33748499 + 135808; 240/1000, 33749598 + 136764; 240/1000, 33749173 + 136796; 240/1000) | 33910 33911 33912 (3.5 s; others 137041 in 1; serving + others per window; warm/count watch frees: 33774413 + 136055; 240/1000, 33774576 + 136757; 240/1000, 33774807 + 137041; 240/1000) |  |
| `half-close-reply-own` | 28,784 | 28,805 | +21 | +0.073% | 28796 28784 28778 (2.0 s; others 130336 in 1; serving + others per window; warm/count watch frees: 28666058 + 130335; 240/1000, 28653167 + 130336; 240/1000, 28648151 + 130335; 240/1000) | 28827 28805 28799 (2.2 s; others 130346 in 1; serving + others per window; warm/count watch frees: 28696965 + 130345; 240/1000, 28674993 + 130335; 240/1000, 28668929 + 130346; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,077 | 26,098 | +21 | +0.081% | 26078 26077 26077 (task only; thread totals for context; 9.3 s; others 389133 in 1; serving + others per window; warm/count watch frees: 38532481 + 386678; 240/1000, 38563657 + 386371; 240/1000, 38556377 + 389133; 240/1000) | 26098 26098 26097 (task only; thread totals for context; 9.2 s; others 387683 in 1; serving + others per window; warm/count watch frees: 38561230 + 387683; 240/1000, 38549129 + 387020; 240/1000, 38507462 + 385960; 240/1000) |  |
| `closing-drain-own` | 26,024 | 25,987 | -37 | -0.142% | 26124 25938 26024 (2.0 s; others 128629 in 1; serving + others per window; warm/count watch frees: 25994886 + 128629; 240/1000, 25809486 + 128619; 240/1000, 25895391 + 128619; 240/1000) | 26080 25987 25777 (1.9 s; others 130336 in 1; serving + others per window; warm/count watch frees: 25949678 + 130336; 240/1000, 25857019 + 130336; 240/1000, 25646674 + 130336; 240/1000) |  |
| `body-reset-own` | 42,929 | 42,950 | +21 | +0.049% | 42929 42929 42929 (5.4 s; others 126354 in 1; serving + others per window; warm/count watch frees: 42802732 + 126316; 240/1000, 42802871 + 126200; 240/1000, 42803122 + 126354; 240/1000) | 42950 42950 42950 (5.3 s; others 126359 in 1; serving + others per window; warm/count watch frees: 42823574 + 126243; 240/1000, 42823677 + 126207; 240/1000, 42823635 + 126359; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,006 | 125,268 | +262 | +0.210% | 125047 125006 124991 (2.3 s; others 152797 in 1; serving + others per window; warm/count watch frees: 124894537 + 152606; 240/1000, 124853366 + 152756; 240/1000, 124837934 + 152797; 240/1000) | 125318 125268 125254 (2.3 s; others 152799 in 1; serving + others per window; warm/count watch frees: 125165540 + 152756; 240/1000, 125114711 + 152799; 240/1000, 125100851 + 152799; 240/1000) |  |
| `text-planned` | 9,292 | 9,174 | -118 | -1.270% | 9292 9292 9292 (0.7 s; others 0 in 1) | 9174 9174 9174 (0.6 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,953 | 9,509 | -444 | -4.461% | 9953 9953 9954 (0.7 s; others 0 in 1) | 9509 9509 9509 (0.6 s; others 0 in 1) |  |
| `words-deadline` | 11,011 | 10,891 | -120 | -1.090% | 11011 11012 11011 (0.6 s; others 0 in 1) | 10891 10891 10891 (0.7 s; others 0 in 1) |  |
| `words-compression` | 10,089 | 9,596 | -493 | -4.887% | 10089 10089 10089 (0.7 s; others 0 in 1) | 9596 9596 9596 (0.7 s; others 0 in 1) |  |
| `words-origins` | 9,292 | 9,174 | -118 | -1.270% | 9292 9292 9292 (0.7 s; others 0 in 1) | 9174 9174 9174 (0.7 s; others 0 in 1) |  |
| `words-error-pages` | 13,862 | 13,874 | +12 | +0.087% | 13862 13862 13862 (0.6 s; others 0 in 1) | 13874 13874 13874 (0.7 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,208 | 6,224 | +16 | +0.258% | 6207 6208 6208 (0.6 s; others 0 in 1) | 6225 6224 6224 (0.6 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,618 | 10,634 | +16 | +0.151% | 10615 10618 10618 (0.7 s; others 0 in 1) | 10634 10634 10634 (0.7 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,490 | 7,507 | +17 | +0.227% | 7490 7490 7490 (0.6 s; others 0 in 1) | 7507 7507 7507 (0.6 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,695 | 11,706 | +11 | +0.094% | 11695 11694 11695 (0.7 s; others 0 in 1) | 11706 11706 11706 (0.7 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,207 | 6,224 | +17 | +0.274% | 6207 6207 6207 (0.7 s; others 0 in 1) | 6224 6224 6224 (0.6 s; others 0 in 1) |  |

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
| `json-read-wide` | 11.00 | 9.00 | -2,000 in 1,000 | -18.18% | 11,000 and 11,000 frees | 9,000 and 9,000 frees |  |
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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,141,888) 30,698,400 (31,141,888) 30,698,400 (31,133,696) | 30,698,400 (31,137,792) 30,698,400 (31,137,792) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,266,560) 34,698,400 (35,205,120) 34,698,400 (35,196,928) | 34,698,400 (35,201,024) 34,698,400 (35,201,024) 34,698,400 (35,196,928) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,888,320) 21,347,168 (8,822,784) 21,347,168 (8,818,688) | 21,355,360 (8,798,208) 21,347,168 (8,826,880) 21,347,168 (8,822,784) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,137,792) 30,698,400 (31,141,888) | 30,698,400 (31,137,792) 30,698,400 (31,137,792) 30,698,400 (31,145,984) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,262,464) 34,698,400 (35,262,464) 34,698,400 (35,192,832) | 34,698,400 (35,196,928) 34,698,400 (35,196,928) 34,698,400 (35,192,832) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,355,360 (8,847,360) 21,343,072 (8,818,688) 21,347,168 (8,826,880) | 21,355,360 (8,851,456) 21,347,168 (8,814,592) 21,347,168 (8,830,976) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9515008 before, 40656896 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9580544 before, 40722432 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9437184 before, 40570880 after, 31133696 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9584640 before, 40722432 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9494528 before, 40632320 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9621504 before, 40759296 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7053 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9416704 before, 44683264 after, 35266560 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7041 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9428992 before, 44634112 after, 35205120 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9445376 before, 44642304 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9396224 before, 44597248 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9793536 before, 44994560 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9478144 before, 44675072 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21347168 live bytes; resident 1778 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9318400 before, 18206720 after, 8888320 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9515008 before, 18337792 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9306112 before, 18124800 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 1: 21355360 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9506816 before, 18305024 after, 8798208 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9494528 before, 18321408 after, 8826880 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9486336 before, 18309120 after, 8822784 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9658368 before, 40796160 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9297920 before, 40435712 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9646080 before, 40787968 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9527296 before, 40665088 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9547776 before, 40685568 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9560064 before, 40706048 after, 31145984 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7052 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9527296 before, 44789760 after, 35262464 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7052 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9523200 before, 44785664 after, 35262464 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9601024 before, 44793856 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9564160 before, 44761088 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9650176 before, 44847104 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9474048 before, 44666880 after, 35192832 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21355360 live bytes; resident 1769 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9252864 before, 18100224 after, 8847360 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9445376 before, 18264064 after, 8818688 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9625600 before, 18452480 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21355360 live bytes; resident 1770 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9465856 before, 18317312 after, 8851456 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9510912 before, 18325504 after, 8814592 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1766 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9506816 before, 18337792 after, 8830976 grown, in 4096-byte pages)
```
