## What a request costs: `aaa1d76b1` against `5c80bf648`

**Declared measured: these counts are reported and decide nothing.** As counted they would pass. Read from the description: `Request path: measured`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,040 | 13,061 | +21 | +0.161% | 13040 13040 13040 (0.6 s; others 0 in 1) | 13061 13061 13061 (0.7 s; others 0 in 1) |  |
| `post` | 11,429 | 10,819 | -610 | -5.337% | 11429 11429 11429 (0.6 s; others 0 in 1) | 10819 10819 10819 (0.7 s; others 0 in 1) |  |
| `post-absolute` | 14,242 | 13,621 | -621 | -4.360% | 14242 14242 14242 (0.6 s; others 0 in 1) | 13621 13621 13621 (0.6 s; others 0 in 1) |  |
| `unstaged` | 9,913 | 9,934 | +21 | +0.212% | 9913 9913 9913 (0.7 s; others 0 in 1) | 9934 9934 9933 (0.6 s; others 0 in 1) |  |
| `pipeline` | 8,630 | 8,652 | +22 | +0.255% | 8631 8630 8630 (0.7 s; others 0 in 1) | 8652 8652 8652 (0.6 s; others 0 in 1) |  |
| `text` | 14,118 | 14,133 | +15 | +0.106% | 14118 14118 14118 (0.6 s; others 0 in 1) | 14133 14133 14133 (0.7 s; others 0 in 1) |  |
| `page` | 27,319 | 27,334 | +15 | +0.055% | 27319 27319 27320 (0.6 s; others 0 in 1) | 27334 27334 27334 (0.6 s; others 0 in 1) |  |
| `page-prose` | 19,495 | 19,510 | +15 | +0.077% | 19494 19495 19495 (0.6 s; others 0 in 1) | 19510 19510 19510 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,002 | 32,016 | +14 | +0.044% | 32002 32002 32002 (0.7 s; others 0 in 1) | 32016 32016 32016 (0.7 s; others 0 in 1) |  |
| `prefill-f32` | 19,190 | 19,211 | +21 | +0.109% | 19190 19190 19190 (0.7 s; others 0 in 1) | 19211 19211 19211 (0.7 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,230 | 19,257 | +27 | +0.140% | 19230 19230 19230 (0.7 s; others 0 in 1) | 19257 19257 19257 (0.7 s; others 0 in 1) |  |
| `prefill-f64` | 20,053 | 20,075 | +22 | +0.110% | 20053 20053 20053 (0.7 s; others 0 in 1) | 20075 20075 20075 (0.6 s; others 0 in 1) |  |
| `get-browser` | 19,573 | 19,595 | +22 | +0.112% | 19573 19573 19573 (0.6 s; others 0 in 1) | 19595 19595 19595 (0.7 s; others 0 in 1) |  |
| `text-browser` | 22,183 | 22,199 | +16 | +0.072% | 22183 22183 22183 (0.6 s; others 0 in 1) | 22199 22199 22199 (0.7 s; others 0 in 1) |  |
| `page-browser` | 205,766 | 205,842 | +76 | +0.037% | 205766 205766 205765 (0.9 s; others 0 in 1) | 205842 205842 205841 (1.0 s; others 243 in 1) |  |
| `get-any` | 12,956 | 12,979 | +23 | +0.178% | 12956 12956 12956 (0.7 s; others 0 in 1) | 12979 12979 12979 (0.6 s; others 0 in 1) |  |
| `unstaged-any` | 9,828 | 9,851 | +23 | +0.234% | 9828 9828 9828 (0.7 s; others 0 in 1) | 9851 9851 9851 (0.7 s; others 0 in 1) |  |
| `get-any-last` | 19,746 | 19,774 | +28 | +0.142% | 19747 19746 19746 (0.6 s; others 0 in 1) | 19774 19774 19774 (0.7 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,379 | 15,405 | +26 | +0.169% | 15379 15379 15379 (0.6 s; others 0 in 1) | 15405 15405 15405 (0.6 s; others 0 in 1) |  |
| `unstaged-any-name` | 9,973 | 9,997 | +24 | +0.241% | 9973 9973 9973 (0.6 s; others 0 in 1) | 9996 9997 9997 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,928 | 22,951 | +23 | +0.100% | 22928 22928 22928 (0.7 s; others 0 in 1) | 22951 22951 22951 (0.7 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,071 | 23,095 | +24 | +0.104% | 23071 23072 23071 (0.7 s; others 0 in 1) | 23094 23095 23095 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,836 | 9,859 | +23 | +0.234% | 9836 9836 9836 (0.6 s; others 0 in 1) | 9859 9859 9859 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 9,975 | 9,996 | +21 | +0.211% | 9975 9975 9975 (0.7 s; others 0 in 1) | 9996 9996 9996 (0.7 s; others 0 in 1) |  |
| `unstaged-fields` | 12,017 | 12,042 | +25 | +0.208% | 12017 12017 12017 (0.7 s; others 0 in 1) | 12042 12042 12042 (0.6 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,289 | 9,310 | +21 | +0.226% | 9289 9289 9289 (0.7 s; others 0 in 1) | 9310 9310 9310 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,007 | 8,029 | +22 | +0.275% | 8007 8007 8007 (0.7 s; others 0 in 1) | 8029 8029 8029 (0.7 s; others 0 in 1) |  |
| `media` | 14,009 | 14,024 | +15 | +0.107% | 14009 14009 14009 (0.7 s; others 0 in 1) | 14024 14024 14024 (0.7 s; others 0 in 1) |  |
| `media-stream` | 16,332 | 16,353 | +21 | +0.129% | 16332 16332 16332 (0.6 s; others 0 in 1) | 16353 16353 16353 (0.6 s; others 0 in 1) |  |
| `json` | 14,373 | 14,388 | +15 | +0.104% | 14372 14373 14373 (0.5 s; others 0 in 1) | 14388 14388 14387 (0.7 s; others 0 in 1) |  |
| `json-prose` | 20,653 | 20,667 | +14 | +0.068% | 20655 20652 20653 (0.7 s; others 0 in 1) | 20667 20667 20667 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 8,886 | 8,781 | -105 | -1.182% | 8886 8886 8886 (0.6 s; others 0 in 1) | 8781 8781 8781 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 10,381 | 9,626 | -755 | -7.273% | 10381 10381 10382 (0.6 s; others 0 in 1) | 9626 9626 9626 (0.6 s; others 0 in 1) |  |
| `json-read-nginx` | 11,551 | 10,372 | -1,179 | -10.207% | 11551 11551 11551 (0.6 s; others 0 in 1) | 10372 10372 10372 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 13,750 | 11,608 | -2,142 | -15.578% | 13750 13750 13750 (0.6 s; others 0 in 1) | 11608 11608 11608 (0.6 s; others 0 in 1) |  |
| `json-read-node-auth` | 14,729 | 12,178 | -2,551 | -17.320% | 14729 14729 14729 (0.7 s; others 0 in 1) | 12178 12178 12178 (0.6 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,562 | 18,608 | +46 | +0.248% | 18562 18562 18562 (0.6 s; others 0 in 1) | 18608 18608 18608 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 16,767 | 13,226 | -3,541 | -21.119% | 16767 16767 16767 (0.6 s; others 0 in 1) | 13226 13226 13226 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 16,815 | 13,268 | -3,547 | -21.094% | 16815 16815 16815 (0.6 s; others 0 in 1) | 13268 13268 13268 (0.7 s; others 0 in 1) |  |
| `json-read-identity` | 16,352 | 12,997 | -3,355 | -20.517% | 16352 16352 16352 (0.6 s; others 0 in 1) | 12997 12997 12997 (0.7 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 17,397 | 13,588 | -3,809 | -21.895% | 17397 17397 17397 (0.6 s; others 0 in 1) | 13588 13588 13588 (0.5 s; others 0 in 1) |  |
| `json-read-api-key` | 14,527 | 14,552 | +25 | +0.172% | 14527 14527 14527 (0.6 s; others 0 in 1) | 14552 14552 14552 (0.6 s; others 0 in 1) |  |
| `json-read-wide` | 21,130 | 16,027 | -5,103 | -24.150% | 21130 21130 21130 (0.7 s; others 0 in 1) | 16027 16027 16027 (0.7 s; others 0 in 1) |  |
| `json-write` | 11,415 | 11,202 | -213 | -1.866% | 11415 11415 11415 (0.6 s; others 0 in 1) | 11202 11202 11202 (0.7 s; others 0 in 1) |  |
| `json-write-origin` | 13,971 | 13,617 | -354 | -2.534% | 13971 13971 13971 (0.7 s; others 0 in 1) | 13617 13617 13617 (0.7 s; others 0 in 1) |  |
| `json-write-cross-site` | 19,494 | 18,802 | -692 | -3.550% | 19494 19494 19494 (0.6 s; others 0 in 1) | 18802 18802 18801 (0.6 s; others 0 in 1) |  |
| `json-write-cookie` | 12,075 | 11,542 | -533 | -4.414% | 12075 12075 12075 (0.7 s; others 0 in 1) | 11542 11542 11542 (0.7 s; others 0 in 1) |  |
| `json-write-api-key` | 17,497 | 17,523 | +26 | +0.149% | 17497 17497 17497 (0.7 s; others 0 in 1) | 17523 17522 17523 (0.7 s; others 0 in 1) |  |
| `json-write-browser` | 25,093 | 25,111 | +18 | +0.072% | 25093 25093 25093 (0.6 s; others 0 in 1) | 25112 25111 25111 (0.7 s; others 0 in 1) |  |
| `json-value` | 418,044 | 417,782 | -262 | -0.063% | 418044 418045 418043 (1.8 s; others 236 in 1) | 417782 417782 417782 (1.8 s; others 236 in 1) |  |
| `post-fields` | 17,273 | 17,298 | +25 | +0.145% | 17273 17273 17273 (0.5 s; others 0 in 1) | 17298 17298 17298 (0.7 s; others 0 in 1) |  |
| `post-api-key` | 17,529 | 17,546 | +17 | +0.097% | 17529 17529 17529 (0.6 s; others 0 in 1) | 17546 17546 17546 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,127 | 17,147 | +20 | +0.117% | 17127 17127 17127 (0.7 s; others 0 in 1) | 17147 17147 17147 (0.6 s; others 0 in 1) |  |
| `cookie-path` | 18,013 | 18,034 | +21 | +0.117% | 18013 18013 18013 (0.7 s; others 0 in 1) | 18034 18034 18034 (0.7 s; others 0 in 1) |  |
| `redirect-target` | 19,961 | 19,973 | +12 | +0.060% | 19961 19961 19961 (0.6 s; others 0 in 1) | 19973 19973 19973 (0.6 s; others 0 in 1) |  |
| `rebuilt-json` | 15,042 | 15,055 | +13 | +0.086% | 15042 15042 15040 (0.6 s; others 0 in 1) | 15055 15055 15055 (0.6 s; others 0 in 1) |  |
| `static-get` | 19,826 | 19,834 | +8 | +0.040% | 19826 19826 19826 (0.6 s; others 0 in 1) | 19834 19834 19833 (0.7 s; others 0 in 1) |  |
| `static-range` | 21,090 | 21,095 | +5 | +0.024% | 21090 21090 21090 (0.7 s; others 0 in 1) | 21094 21095 21095 (0.8 s; others 0 in 1) |  |
| `static-match-range` | 22,501 | 22,502 | +1 | +0.004% | 22501 22501 22501 (0.8 s; others 0 in 1) | 22502 22502 22502 (0.7 s; others 0 in 1) |  |
| `static-stale-range` | 22,528 | 22,529 | +1 | +0.004% | 22527 22528 22528 (0.7 s; others 0 in 1) | 22529 22529 22529 (0.8 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,680 | 22,683 | +3 | +0.013% | 22680 22680 22680 (0.6 s; others 0 in 1) | 22683 22683 22683 (0.7 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,245 | 23,246 | +1 | +0.004% | 23244 23245 23245 (0.7 s; others 0 in 1) | 23246 23246 23246 (0.7 s; others 0 in 1) |  |
| `static-304-identity` | 18,406 | 18,411 | +5 | +0.027% | 18406 18406 18406 (0.7 s; others 0 in 1) | 18411 18411 18411 (0.6 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,020 | 19,027 | +7 | +0.037% | 19020 19020 19020 (0.7 s; others 0 in 1) | 19027 19027 19026 (0.6 s; others 0 in 1) |  |
| `static-304-zstd` | 20,182 | 20,192 | +10 | +0.050% | 20182 20182 20182 (0.6 s; others 0 in 1) | 20192 20192 20192 (0.7 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,189 | 22,200 | +11 | +0.050% | 22189 22189 22190 (0.7 s; others 0 in 1) | 22200 22200 22200 (0.7 s; others 0 in 1) |  |
| `screen-json` | 18,704 | 18,716 | +12 | +0.064% | 18704 18704 18704 (0.6 s; others 0 in 1) | 18716 18716 18716 (0.6 s; others 0 in 1) |  |
| `post-chunked` | 20,596 | 19,757 | -839 | -4.074% | 20596 20596 20596 (0.5 s; others 0 in 1) | 19757 19757 19757 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions` | 47,381 | 46,551 | -830 | -1.752% | 47381 47381 47382 (0.7 s; others 0 in 1) | 46551 46551 46551 (0.7 s; others 0 in 1) |  |
| `get-10` | 15,083 | 15,118 | +35 | +0.232% | 15083 15083 15083 (0.6 s; others 0 in 1) | 15118 15118 15118 (0.7 s; others 0 in 1) |  |
| `options-star` | 15,064 | 15,073 | +9 | +0.060% | 15064 15064 15064 (0.7 s; others 0 in 1) | 15073 15073 15073 (0.7 s; others 0 in 1) |  |
| `connect-tunnel` | 20,515 | 20,436 | -79 | -0.385% | 20529 20515 20510 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20400606 + 128619; 240/1000, 20384826 + 130292; 240/1000, 20381734 + 128620; 240/1000) | 20457 20436 20430 (1.8 s; others 130293 in 1; serving + others per window; warm/count watch frees: 20326848 + 130292; 240/1000, 20305439 + 130292; 240/1000, 20300166 + 130293; 240/1000) |  |
| `connect-portless` | 20,680 | 20,594 | -86 | -0.416% | 20710 20680 20672 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20581230 + 128619; 240/1000, 20549801 + 130292; 240/1000, 20541214 + 130292; 240/1000) | 20601 20594 20591 (2.0 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20470691 + 130292; 240/1000, 20463568 + 130292; 240/1000, 20460333 + 130292; 240/1000) |  |
| `empty-leading-lines` | 14,648 | 14,672 | +24 | +0.164% | 14651 14648 14646 (4.0 s; others 130773 in 1; serving + others per window; warm/count watch frees: 14520652 + 130773; 240/1000, 14517192 + 130725; 240/1000, 14514979 + 130769; 240/1000) | 14693 14672 14661 (4.0 s; others 130768 in 1; serving + others per window; warm/count watch frees: 14562797 + 130682; 240/1000, 14541121 + 130768; 240/1000, 14530758 + 130726; 240/1000) |  |
| `long-method-head` | 22,347 | 22,356 | +9 | +0.040% | 22351 22347 22347 (4.1 s; others 128190 in 1; serving + others per window; warm/count watch frees: 22223207 + 128149; 240/1000, 22218324 + 128190; 240/1000, 22218636 + 128190; 240/1000) | 22387 22356 22353 (4.3 s; others 128233 in 1; serving + others per window; warm/count watch frees: 22259164 + 128149; 240/1000, 22227709 + 128192; 240/1000, 22224922 + 128233; 240/1000) |  |
| `short-method-head` | 15,401 | 15,412 | +11 | +0.071% | 15412 15401 15396 (4.2 s; others 128234 in 1; serving + others per window; warm/count watch frees: 15283866 + 128063; 240/1000, 15273045 + 128148; 240/1000, 15267429 + 128234; 240/1000) | 15424 15412 15405 (4.2 s; others 129679 in 1; serving + others per window; warm/count watch frees: 15295745 + 128235; 240/1000, 15283909 + 128246; 240/1000, 15275350 + 129679; 240/1000) |  |
| `post-long-many-fields` (per connection) | 45,166 | 45,196 | +30 | +0.066% | 45166 45144 45281 (6.1 s; others 154523 in 1; serving + others per window; warm/count watch frees: 45013099 + 153288; 240/1000, 44990608 + 153330; 240/1000, 45126757 + 154523; 240/1000) | 45196 45206 45168 (5.1 s; others 153337 in 1; serving + others per window; warm/count watch frees: 45042701 + 153287; 240/1000, 45053024 + 153337; 240/1000, 45015280 + 153079; 240/1000) |  |
| `post-long-method-byte` (per connection) | 45,115 | 45,190 | +75 | +0.166% | 45115 45258 45105 (6.2 s; others 155274 in 1; serving + others per window; warm/count watch frees: 44961477 + 153079; 240/1000, 45102396 + 155274; 240/1000, 44963885 + 141237; 240/1000) | 45194 45190 45179 (5.2 s; others 153358 in 1; serving + others per window; warm/count watch frees: 45041007 + 153245; 240/1000, 45036348 + 153358; 240/1000, 45025916 + 153050; 240/1000) |  |
| `many-request-fields` | 32,455 | 32,497 | +42 | +0.129% | 32475 32455 32447 (4.1 s; others 137793 in 1; serving + others per window; warm/count watch frees: 32337172 + 137793; 240/1000, 32323988 + 130724; 240/1000, 32316582 + 130682; 240/1000) | 32554 32497 32472 (5.3 s; others 137794 in 1; serving + others per window; warm/count watch frees: 32418479 + 135342; 240/1000, 32365084 + 131721; 240/1000, 32334482 + 137794; 240/1000) |  |
| `unstaged-any-long-split` | 31,371 | 31,411 | +40 | +0.128% | 31371 31371 31372 (3.9 s; others 972 in 1) | 31411 31411 31410 (4.0 s; others 972 in 1) |  |
| `close` | 23,133 | 23,035 | -98 | -0.424% | 23151 23133 23118 (2.1 s; others 136410 in 1; serving + others per window; warm/count watch frees: 23014545 + 136409; 240/1000, 22996600 + 136410; 240/1000, 22987574 + 130335; 240/1000) | 23055 23034 23035 (2.0 s; others 130337 in 1; serving + others per window; warm/count watch frees: 22924697 + 130336; 240/1000, 22903653 + 130336; 240/1000, 22905115 + 130337; 240/1000) |  |
| `switch` | 37,210 | 37,177 | -33 | -0.089% | 37232 37210 37209 (2.0 s; others 136460 in 1; serving + others per window; warm/count watch frees: 37095372 + 136450; 240/1000, 37073285 + 136450; 240/1000, 37072473 + 136460; 240/1000) | 37201 37169 37177 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37064500 + 136459; 240/1000, 37032258 + 136450; 240/1000, 37040729 + 136450; 240/1000) |  |
| `get-log` | 15,184 | 15,198 | +14 | +0.092% | 15184 15184 15184 (0.7 s; others 0 in 1) | 15199 15198 15198 (0.6 s; others 0 in 1) |  |
| `get-own` | 13,040 | 13,061 | +21 | +0.161% | 13040 13040 13040 (0.6 s; others 0 in 1) | 13061 13061 13061 (0.7 s; others 0 in 1) |  |
| `post-own` | 11,429 | 10,819 | -610 | -5.337% | 11429 11429 11429 (0.7 s; others 0 in 1) | 10819 10819 10819 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,913 | 9,934 | +21 | +0.212% | 9912 9913 9913 (0.6 s; others 0 in 1) | 9934 9933 9934 (0.7 s; others 0 in 1) |  |
| `pipeline-own` | 8,631 | 8,653 | +22 | +0.255% | 8631 8631 8631 (0.7 s; others 0 in 1) | 8653 8653 8653 (0.7 s; others 0 in 1) |  |
| `get-browser-own` | 19,573 | 19,595 | +22 | +0.112% | 19573 19573 19573 (0.7 s; others 0 in 1) | 19595 19595 19596 (0.7 s; others 0 in 1) |  |
| `page-browser-own` | 205,765 | 205,842 | +77 | +0.037% | 205766 205765 205765 (0.8 s; others 0 in 1) | 205842 205841 205842 (0.9 s; others 243 in 1) |  |
| `unstaged-any-long-own` | 22,927 | 22,950 | +23 | +0.100% | 22928 22927 22927 (0.6 s; others 0 in 1) | 22950 22950 22950 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,371 | 31,410 | +39 | +0.124% | 31371 31371 31372 (3.7 s; others 972 in 1) | 31411 31410 31410 (3.8 s; others 972 in 1) |  |
| `post-chunked-own` | 20,596 | 19,757 | -839 | -4.074% | 20596 20596 20596 (0.6 s; others 0 in 1) | 19757 19757 19757 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 47,381 | 46,550 | -831 | -1.754% | 47381 47381 47381 (0.7 s; others 0 in 1) | 46550 46550 46550 (0.7 s; others 0 in 1) |  |
| `close-own` | 23,133 | 23,035 | -98 | -0.424% | 23140 23133 23133 (1.9 s; others 136400 in 1; serving + others per window; warm/count watch frees: 23009490 + 130336; 240/1000, 22996591 + 136400; 240/1000, 22996355 + 136400; 240/1000) | 23050 23035 23024 (2.1 s; others 130346 in 1; serving + others per window; warm/count watch frees: 22919436 + 130346; 240/1000, 22905050 + 130335; 240/1000, 22894154 + 130337; 240/1000) |  |
| `switch-own` | 37,224 | 37,174 | -50 | -0.134% | 37226 37224 37207 (2.0 s; others 136460 in 1; serving + others per window; warm/count watch frees: 37089160 + 136459; 240/1000, 37087232 + 136450; 240/1000, 37070960 + 136460; 240/1000) | 37199 37174 37169 (2.0 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37062168 + 136459; 240/1000, 37037720 + 136450; 240/1000, 37032298 + 136450; 240/1000) |  |
| `get-10-own` | 15,083 | 15,117 | +34 | +0.225% | 15083 15083 15085 (0.5 s; others 0 in 1) | 15117 15117 15117 (0.7 s; others 0 in 1) |  |
| `options-star-own` | 15,064 | 15,073 | +9 | +0.060% | 15064 15064 15064 (0.7 s; others 0 in 1) | 15073 15073 15073 (0.6 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,512 | 20,434 | -78 | -0.380% | 20535 20508 20512 (2.0 s; others 128630 in 1; serving + others per window; warm/count watch frees: 20406120 + 128629; 240/1000, 20379415 + 128620; 240/1000, 20383433 + 128630; 240/1000) | 20456 20434 20430 (2.0 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20325209 + 130292; 240/1000, 20303384 + 130292; 240/1000, 20300011 + 130291; 240/1000) |  |
| `connect-portless-own` | 20,680 | 20,594 | -86 | -0.416% | 20697 20678 20680 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20566503 + 130291; 240/1000, 20549322 + 128619; 240/1000, 20549899 + 130292; 240/1000) | 20629 20594 20585 (1.9 s; others 130302 in 1; serving + others per window; warm/count watch frees: 20498230 + 130292; 240/1000, 20463454 + 130292; 240/1000, 20454889 + 130302; 240/1000) |  |
| `empty-leading-lines-own` | 14,651 | 14,665 | +14 | +0.096% | 14667 14648 14651 (4.0 s; others 130771 in 1; serving + others per window; warm/count watch frees: 14536068 + 130771; 240/1000, 14517389 + 130725; 240/1000, 14520570 + 130725; 240/1000) | 14683 14664 14665 (4.1 s; others 130768 in 1; serving + others per window; warm/count watch frees: 14552317 + 130682; 240/1000, 14533007 + 130768; 240/1000, 14534337 + 130725; 240/1000) |  |
| `long-method-head-own` | 22,344 | 22,359 | +15 | +0.067% | 22346 22344 22344 (4.2 s; others 129722 in 1; serving + others per window; warm/count watch frees: 22217662 + 128190; 240/1000, 22214476 + 129722; 240/1000, 22214562 + 129722; 240/1000) | 22367 22359 22350 (4.1 s; others 129722 in 1; serving + others per window; warm/count watch frees: 22239043 + 128106; 240/1000, 22229325 + 129722; 240/1000, 22221532 + 128147; 240/1000) |  |
| `short-method-head-own` | 15,401 | 15,412 | +11 | +0.071% | 15412 15401 15390 (4.1 s; others 128190 in 1; serving + others per window; warm/count watch frees: 15283412 + 128146; 240/1000, 15272605 + 128190; 240/1000, 15261395 + 128190; 240/1000) | 15416 15412 15402 (4.1 s; others 129722 in 1; serving + others per window; warm/count watch frees: 15287941 + 128232; 240/1000, 15283684 + 128147; 240/1000, 15272063 + 129722; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 45,125 | 45,195 | +70 | +0.155% | 45125 45130 45119 (5.1 s; others 153326 in 1; serving + others per window; warm/count watch frees: 44971797 + 153287; 240/1000, 44976494 + 153326; 240/1000, 44965970 + 153114; 240/1000) | 45195 45178 45196 (5.1 s; others 153336 in 1; serving + others per window; warm/count watch frees: 45042263 + 153087; 240/1000, 45024762 + 153078; 240/1000, 45042726 + 153336; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 45,132 | 45,192 | +60 | +0.133% | 45159 45122 45132 (5.1 s; others 153287 in 1; serving + others per window; warm/count watch frees: 45005641 + 153136; 240/1000, 44969179 + 153280; 240/1000, 44978523 + 153287; 240/1000) | 45208 45192 45174 (5.1 s; others 153253 in 1; serving + others per window; warm/count watch frees: 45054709 + 153043; 240/1000, 45038517 + 153208; 240/1000, 45020606 + 153253; 240/1000) |  |
| `many-request-fields-own` | 32,459 | 32,479 | +20 | +0.062% | 32463 32459 32458 (4.1 s; others 137794 in 1; serving + others per window; warm/count watch frees: 32332346 + 130816; 240/1000, 32321370 + 137794; 240/1000, 32320731 + 137545; 240/1000) | 32479 32472 32480 (4.2 s; others 137630 in 1; serving + others per window; warm/count watch frees: 32348639 + 130807; 240/1000, 32334678 + 136932; 240/1000, 32342845 + 137630; 240/1000) |  |
| `json-compressed-own` | 102,494 | 101,989 | -505 | -0.493% | 102494 102494 102494 (0.9 s; others 0 in 1) | 101989 101989 101989 (0.9 s; others 0 in 1) |  |
| `get-handed-own` | 13,040 | 13,061 | +21 | +0.161% | 13040 13041 13040 (0.6 s; others 0 in 1) | 13062 13061 13061 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,289 | 17,316 | +27 | +0.156% | 17289 17289 17289 (0.7 s; others 0 in 1) | 17316 17316 17316 (0.7 s; others 0 in 1) |  |
| `reset-own` | 23,462 | 23,493 | +31 | +0.132% | 23423 23474 23462 (3.0 s; others 152923 in 1; serving + others per window; warm/count watch frees: 23271365 + 152052; 240/1000, 23322632 + 151544; 240/1000, 23309379 + 152923; 240/1000) | 23493 23501 23454 (3.2 s; others 152906 in 1; serving + others per window; warm/count watch frees: 23341034 + 152113; 240/1000, 23348440 + 152905; 240/1000, 23301528 + 152906; 240/1000) |  |
| `unsendable-head-own` | 16,645 | 16,678 | +33 | +0.198% | 16652 16645 16636 (2.0 s; others 130424 in 1; serving + others per window; warm/count watch frees: 16521547 + 130424; 240/1000, 16514284 + 130413; 240/1000, 16505793 + 130414; 240/1000) | 16678 16668 16678 (2.0 s; others 130424 in 1; serving + others per window; warm/count watch frees: 16547723 + 130424; 240/1000, 16538235 + 130211; 240/1000, 16547684 + 130211; 240/1000) |  |
| `quiet-timeout-own` | 29,405 | 29,455 | +50 | +0.170% | 29423 29395 29405 (7.2 s; others 309543 in 1; serving + others per window; warm/count watch frees: 29113677 + 309543; 240/1000, 29087404 + 307686; 240/1000, 29095708 + 309026; 240/1000) | 29455 29476 29437 (7.2 s; others 311772 in 1; serving + others per window; warm/count watch frees: 29148833 + 306655; 240/1000, 29164417 + 311772; 240/1000, 29127454 + 309511; 240/1000) |  |
| `quiet-timeout-10-own` | 26,162 | 26,199 | +37 | +0.141% | 26162 26204 26143 (7.2 s; others 309037 in 1; serving + others per window; warm/count watch frees: 25854564 + 307303; 240/1000, 25895739 + 308659; 240/1000, 25833786 + 309037; 240/1000) | 26211 26199 26181 (7.2 s; others 308755 in 1; serving + others per window; warm/count watch frees: 25903934 + 307164; 240/1000, 25891873 + 307551; 240/1000, 25872007 + 308755; 240/1000) |  |
| `idle-feed-own` | 33,885 | 33,916 | +31 | +0.091% | 33885 33886 33885 (3.5 s; others 136771 in 1; serving + others per window; warm/count watch frees: 33748729 + 136062; 240/1000, 33749602 + 136771; 240/1000, 33749034 + 135857; 240/1000) | 33915 33916 33916 (3.6 s; others 137048 in 1; serving + others per window; warm/count watch frees: 33778560 + 136064; 240/1000, 33779197 + 137048; 240/1000, 33778970 + 136957; 240/1000) |  |
| `half-close-reply-own` | 28,784 | 28,811 | +27 | +0.094% | 28796 28784 28781 (2.0 s; others 130336 in 1; serving + others per window; warm/count watch frees: 28665732 + 130335; 240/1000, 28654086 + 130335; 240/1000, 28650572 + 130336; 240/1000) | 28828 28811 28802 (2.1 s; others 130346 in 1; serving + others per window; warm/count watch frees: 28698085 + 130335; 240/1000, 28680881 + 130336; 240/1000, 28671352 + 130346; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,078 | 26,102 | +24 | +0.092% | 26078 26078 26077 (task only; thread totals for context; 9.4 s; others 388693 in 1; serving + others per window; warm/count watch frees: 38558674 + 385796; 240/1000, 38518664 + 385797; 240/1000, 38526894 + 388693; 240/1000) | 26101 26102 26102 (task only; thread totals for context; 9.2 s; others 385630 in 1; serving + others per window; warm/count watch frees: 38580528 + 385265; 240/1000, 38555990 + 385102; 240/1000, 38569765 + 385630; 240/1000) |  |
| `closing-drain-own` | 26,001 | 25,944 | -57 | -0.219% | 26150 26001 25778 (2.0 s; others 128629 in 1; serving + others per window; warm/count watch frees: 26021707 + 128619; 240/1000, 25872595 + 128629; 240/1000, 25649763 + 128629; 240/1000) | 25944 25959 25920 (2.1 s; others 130346 in 1; serving + others per window; warm/count watch frees: 25813199 + 130336; 240/1000, 25828539 + 130346; 240/1000, 25790127 + 130346; 240/1000) |  |
| `body-reset-own` | 42,929 | 42,954 | +25 | +0.058% | 42929 42929 42929 (5.3 s; others 126246 in 1; serving + others per window; warm/count watch frees: 42802712 + 126207; 240/1000, 42802610 + 126246; 240/1000, 42802825 + 126243; 240/1000) | 42954 42957 42954 (5.2 s; others 127142 in 1; serving + others per window; warm/count watch frees: 42827969 + 126331; 240/1000, 42830000 + 127142; 240/1000, 42827645 + 126359; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,002 | 125,316 | +314 | +0.251% | 125054 125002 124993 (2.4 s; others 157643 in 1; serving + others per window; warm/count watch frees: 124902745 + 151733; 240/1000, 124848866 + 152756; 240/1000, 124835816 + 157643; 240/1000) | 125368 125316 125305 (2.4 s; others 152756 in 1; serving + others per window; warm/count watch frees: 125216828 + 150851; 240/1000, 125164583 + 151044; 240/1000, 125152183 + 152756; 240/1000) |  |
| `text-planned` | 9,292 | 9,182 | -110 | -1.184% | 9292 9292 9292 (0.7 s; others 0 in 1) | 9182 9182 9182 (0.7 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,953 | 9,516 | -437 | -4.391% | 9953 9953 9953 (0.7 s; others 0 in 1) | 9516 9516 9516 (0.7 s; others 0 in 1) |  |
| `words-deadline` | 11,011 | 10,900 | -111 | -1.008% | 11011 11011 11011 (0.7 s; others 0 in 1) | 10900 10900 10900 (0.7 s; others 0 in 1) |  |
| `words-compression` | 10,089 | 9,604 | -485 | -4.807% | 10089 10089 10089 (0.7 s; others 0 in 1) | 9604 9604 9604 (0.7 s; others 0 in 1) |  |
| `words-origins` | 9,292 | 9,183 | -109 | -1.173% | 9292 9292 9293 (0.7 s; others 0 in 1) | 9183 9183 9183 (0.6 s; others 0 in 1) |  |
| `words-error-pages` | 13,862 | 13,877 | +15 | +0.108% | 13862 13862 13862 (0.6 s; others 0 in 1) | 13877 13877 13877 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,207 | 6,228 | +21 | +0.338% | 6207 6207 6207 (0.7 s; others 0 in 1) | 6227 6228 6228 (0.7 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,618 | 10,637 | +19 | +0.179% | 10619 10618 10618 (0.6 s; others 0 in 1) | 10637 10637 10637 (0.6 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,490 | 7,510 | +20 | +0.267% | 7491 7490 7490 (0.6 s; others 0 in 1) | 7510 7510 7510 (0.7 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,696 | 11,709 | +13 | +0.111% | 11696 11696 11696 (0.6 s; others 0 in 1) | 11703 11709 11709 (0.5 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,207 | 6,228 | +21 | +0.338% | 6207 6207 6207 (0.6 s; others 0 in 1) | 6228 6228 6228 (0.7 s; others 0 in 1) |  |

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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,141,888) 30,698,400 (31,141,888) 30,698,400 (31,137,792) | 30,698,400 (31,145,984) 30,698,400 (31,141,888) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,201,024) 34,698,400 (35,192,832) | 34,698,400 (35,205,120) 34,698,400 (35,196,928) 34,698,400 (35,196,928) |  |
| before any byte | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,343,072 (8,818,688) 21,347,168 (8,822,784) 21,347,168 (8,802,304) | 21,347,168 (8,818,688) 21,355,360 (8,843,264) 21,347,168 (8,826,880) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,133,696) | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,141,888) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,196,928) 34,698,400 (35,201,024) | 34,698,400 (35,262,464) 34,698,400 (35,201,024) 34,698,400 (35,196,928) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,347,168 (8,830,976) 21,355,360 (8,826,880) 21,347,168 (8,798,208) | 21,347,168 (8,871,936) 21,347,168 (8,822,784) 21,347,168 (8,896,512) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9752576 before, 40894464 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9719808 before, 40861696 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9854976 before, 40992768 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6229 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9416704 before, 40562688 after, 31145984 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9605120 before, 40747008 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9674752 before, 40812544 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9715712 before, 44912640 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9908224 before, 45109248 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9842688 before, 45035520 after, 35192832 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7041 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9601024 before, 44806144 after, 35205120 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9592832 before, 44789760 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9736192 before, 44933120 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9646080 before, 18464768 after, 8818688 grown, in 4096-byte pages)
base, before any byte, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9797632 before, 18620416 after, 8822784 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9871360 before, 18673664 after, 8802304 grown, in 4096-byte pages)
head, before any byte, run 1: 21347168 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9601024 before, 18419712 after, 8818688 grown, in 4096-byte pages)
head, before any byte, run 2: 21355360 live bytes; resident 1769 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9535488 before, 18378752 after, 8843264 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9830400 before, 18657280 after, 8826880 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9797632 before, 40935424 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9461760 before, 40603648 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6227 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9515008 before, 40648704 after, 31133696 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9535488 before, 40673280 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9666560 before, 40808448 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9756672 before, 40898560 after, 31141888 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9756672 before, 44953600 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9883648 before, 45080576 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9629696 before, 44830720 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7052 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9670656 before, 44933120 after, 35262464 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9728000 before, 44929024 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9609216 before, 44806144 after, 35196928 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1766 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9486336 before, 18317312 after, 8830976 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21355360 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9744384 before, 18571264 after, 8826880 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9613312 before, 18411520 after, 8798208 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1774 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9699328 before, 18571264 after, 8871936 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9625600 before, 18448384 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1779 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9662464 before, 18558976 after, 8896512 grown, in 4096-byte pages)
```
