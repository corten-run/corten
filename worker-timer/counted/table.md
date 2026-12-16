## What a request costs: `2f4f327d3` against `5d34fe245`

**Does not pass as counted:** `post-chunked-extensions` runs 356 more instructions a request than base's 53,559, over the budget of 267 (+0.5%); `post-chunked-extensions-own` runs 355 more instructions a request than base's 53,560, over the budget of 267 (+0.5%); `quiet-timeout-own` runs 291 more instructions a request than base's 30,071, over the budget of 150 (+0.5%); `abandoned-upload-cap-own` runs 177 more instructions a request than base's 26,397, over the budget of 131 (+0.5%). Read from the description: no declaration line. By CONTRIBUTING.md (Pull requests, item 2.1) such a change is measured: say `Request path: measured` on exactly one line of its own in the description, and give what the measured way asks.

The two builds answer differently in `page`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,412 | 13,413 | +1 | +0.007% | 13412 13412 13413 (0.6 s; others 0 in 1) | 13413 13413 13413 (0.6 s; others 0 in 1) |  |
| `post` | 15,520 | 15,522 | +2 | +0.013% | 15520 15520 15521 (0.5 s; others 0 in 1) | 15521 15522 15522 (0.5 s; others 0 in 1) |  |
| `post-absolute` | 18,170 | 18,171 | +1 | +0.006% | 18170 18170 18170 (0.5 s; others 0 in 1) | 18170 18171 18171 (0.5 s; others 0 in 1) |  |
| `unstaged` | 10,124 | 10,124 | 0 | 0.000% | 10123 10124 10124 (0.5 s; others 0 in 1) | 10124 10124 10123 (0.5 s; others 0 in 1) |  |
| `pipeline` | 8,993 | 8,993 | 0 | 0.000% | 8993 8993 8993 (0.5 s; others 0 in 1) | 8993 8993 8993 (0.5 s; others 0 in 1) |  |
| `text` | 14,798 | 14,799 | +1 | +0.007% | 14798 14798 14798 (0.5 s; others 0 in 1) | 14799 14799 14799 (0.5 s; others 0 in 1) |  |
| `page` | 28,626 | 28,627 | +1 | +0.003% | 28626 28626 28626 (0.6 s; others 0 in 1) | 28627 28627 28627 (0.6 s; others 0 in 1) |  |
| `page-public` | 33,462 | 33,463 | +1 | +0.003% | 33462 33462 33462 (0.6 s; others 0 in 1) | 33463 33463 33463 (0.6 s; others 0 in 1) |  |
| `prefill-f32` | 20,494 | 20,495 | +1 | +0.005% | 20494 20494 20494 (0.6 s; others 0 in 1) | 20495 20495 20495 (0.6 s; others 0 in 1) |  |
| `prefill-f32-exact` | 20,534 | 20,535 | +1 | +0.005% | 20534 20534 20534 (0.6 s; others 0 in 1) | 20535 20535 20535 (0.6 s; others 0 in 1) |  |
| `prefill-f64` | 21,383 | 21,384 | +1 | +0.005% | 21383 21383 21383 (0.7 s; others 0 in 1) | 21384 21384 21384 (0.6 s; others 0 in 1) |  |
| `get-browser` | 19,754 | 19,755 | +1 | +0.005% | 19754 19754 19754 (0.5 s; others 0 in 1) | 19755 19755 19755 (0.7 s; others 0 in 1) |  |
| `text-browser` | 22,778 | 22,779 | +1 | +0.004% | 22778 22778 22778 (0.6 s; others 0 in 1) | 22779 22779 22779 (0.6 s; others 0 in 1) |  |
| `page-browser` | 212,179 | 212,291 | +112 | +0.053% | 212179 212179 212179 (0.9 s; others 0 in 1) | 212291 212291 212291 (0.9 s; others 0 in 1) |  |
| `get-any` | 13,330 | 13,331 | +1 | +0.008% | 13330 13330 13330 (0.5 s; others 0 in 1) | 13331 13331 13331 (0.6 s; others 0 in 1) |  |
| `unstaged-any` | 10,041 | 10,041 | 0 | 0.000% | 10041 10041 10041 (0.5 s; others 0 in 1) | 10041 10041 10041 (0.5 s; others 0 in 1) |  |
| `get-any-last` | 19,904 | 19,905 | +1 | +0.005% | 19904 19904 19904 (0.6 s; others 0 in 1) | 19905 19906 19905 (0.6 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,377 | 15,377 | 0 | 0.000% | 15377 15377 15377 (0.5 s; others 0 in 1) | 15377 15377 15377 (0.5 s; others 0 in 1) |  |
| `unstaged-any-name` | 10,189 | 10,189 | 0 | 0.000% | 10189 10189 10189 (0.5 s; others 0 in 1) | 10189 10189 10189 (0.5 s; others 0 in 1) |  |
| `unstaged-any-long` | 23,144 | 23,145 | +1 | +0.004% | 23144 23144 23145 (0.5 s; others 0 in 1) | 23144 23145 23145 (0.5 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,289 | 23,289 | 0 | 0.000% | 23289 23289 23289 (0.5 s; others 0 in 1) | 23289 23289 23289 (0.6 s; others 0 in 1) |  |
| `unstaged-any-short` | 10,058 | 10,058 | 0 | 0.000% | 10058 10058 10058 (0.5 s; others 0 in 1) | 10058 10058 10058 (0.5 s; others 0 in 1) |  |
| `unstaged-subdomain` | 10,198 | 10,198 | 0 | 0.000% | 10198 10198 10198 (0.6 s; others 0 in 1) | 10198 10198 10198 (0.5 s; others 0 in 1) |  |
| `unstaged-fields` | 12,200 | 12,200 | 0 | 0.000% | 12200 12200 12200 (0.5 s; others 0 in 1) | 12200 12200 12200 (0.5 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,544 | 9,544 | 0 | 0.000% | 9544 9544 9544 (0.5 s; others 0 in 1) | 9544 9544 9544 (0.5 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,415 | 8,415 | 0 | 0.000% | 8415 8415 8415 (0.6 s; others 0 in 1) | 8415 8415 8415 (0.6 s; others 0 in 1) |  |
| `media` | 14,688 | 14,689 | +1 | +0.007% | 14688 14688 14688 (0.5 s; others 0 in 1) | 14689 14689 14689 (0.5 s; others 0 in 1) |  |
| `media-stream` | 17,197 | 17,198 | +1 | +0.006% | 17197 17197 17197 (0.6 s; others 0 in 1) | 17198 17198 17198 (0.5 s; others 0 in 1) |  |
| `json` | 15,027 | 15,029 | +2 | +0.013% | 15027 15027 15028 (0.5 s; others 0 in 1) | 15028 15029 15029 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 9,334 | 9,335 | +1 | +0.011% | 9334 9334 9334 (0.5 s; others 0 in 1) | 9335 9335 9335 (0.5 s; others 0 in 1) |  |
| `json-read-curl` | 10,974 | 10,975 | +1 | +0.009% | 10974 10974 10974 (0.5 s; others 0 in 1) | 10975 10975 10975 (0.5 s; others 0 in 1) |  |
| `json-read-nginx` | 12,075 | 12,076 | +1 | +0.008% | 12076 12075 12075 (0.5 s; others 0 in 1) | 12076 12076 12076 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 14,214 | 14,215 | +1 | +0.007% | 14214 14214 14214 (0.5 s; others 0 in 1) | 14215 14215 14215 (0.6 s; others 0 in 1) |  |
| `json-read-node-auth` | 15,141 | 15,142 | +1 | +0.007% | 15141 15141 15141 (0.5 s; others 0 in 1) | 15142 15142 15142 (0.6 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,892 | 18,893 | +1 | +0.005% | 18892 18892 18892 (0.5 s; others 0 in 1) | 18893 18893 18893 (0.6 s; others 0 in 1) |  |
| `json-read-browser` | 17,148 | 17,149 | +1 | +0.006% | 17148 17148 17148 (0.5 s; others 0 in 1) | 17149 17149 17149 (0.5 s; others 0 in 1) |  |
| `json-read-corten` | 17,213 | 17,214 | +1 | +0.006% | 17213 17213 17213 (0.6 s; others 0 in 1) | 17214 17214 17214 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 17,326 | 17,327 | +1 | +0.006% | 17326 17326 17326 (0.5 s; others 0 in 1) | 17327 17327 17327 (0.5 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 17,750 | 17,751 | +1 | +0.006% | 17750 17750 17750 (0.5 s; others 0 in 1) | 17751 17751 17751 (0.5 s; others 0 in 1) |  |
| `json-read-api-key` | 14,780 | 14,781 | +1 | +0.007% | 14780 14780 14780 (0.6 s; others 0 in 1) | 14781 14781 14781 (0.5 s; others 0 in 1) |  |
| `json-read-wide` | 21,458 | 21,459 | +1 | +0.005% | 21458 21458 21458 (0.5 s; others 0 in 1) | 21459 21459 21459 (0.7 s; others 0 in 1) |  |
| `json-write` | 12,341 | 12,342 | +1 | +0.008% | 12341 12341 12341 (0.5 s; others 0 in 1) | 12342 12342 12342 (0.5 s; others 0 in 1) |  |
| `json-write-origin` | 14,568 | 14,569 | +1 | +0.007% | 14568 14568 14568 (0.5 s; others 0 in 1) | 14569 14569 14569 (0.5 s; others 0 in 1) |  |
| `json-write-cross-site` | 20,279 | 20,311 | +32 | +0.158% | 20279 20279 20279 (0.6 s; others 0 in 1) | 20311 20311 20311 (0.5 s; others 0 in 1) |  |
| `json-write-cookie` | 12,946 | 12,947 | +1 | +0.008% | 12946 12946 12946 (0.5 s; others 0 in 1) | 12947 12947 12947 (0.5 s; others 0 in 1) |  |
| `json-write-api-key` | 17,857 | 17,858 | +1 | +0.006% | 17857 17857 17857 (0.5 s; others 0 in 1) | 17858 17858 17858 (0.5 s; others 0 in 1) |  |
| `json-write-browser` | 25,654 | 25,655 | +1 | +0.004% | 25654 25654 25654 (0.6 s; others 0 in 1) | 25655 25655 25655 (0.7 s; others 0 in 1) |  |
| `cookie-path` | 18,991 | 18,992 | +1 | +0.005% | 18991 18991 18991 (0.6 s; others 0 in 1) | 18992 18992 18992 (0.6 s; others 0 in 1) |  |
| `redirect-target` | 20,410 | 20,411 | +1 | +0.005% | 20410 20410 20410 (0.6 s; others 0 in 1) | 20411 20411 20411 (0.6 s; others 0 in 1) |  |
| `rebuilt-json` | 15,589 | 15,590 | +1 | +0.006% | 15589 15589 15589 (0.5 s; others 0 in 1) | 15590 15590 15590 (0.5 s; others 0 in 1) |  |
| `static-get` | 20,896 | 20,899 | +3 | +0.014% | 20896 20896 20896 (0.6 s; others 0 in 1) | 20899 20899 20899 (0.7 s; others 0 in 1) |  |
| `static-range` | 22,408 | 22,409 | +1 | +0.004% | 22408 22408 22408 (0.6 s; others 0 in 1) | 22409 22409 22409 (0.7 s; others 0 in 1) |  |
| `static-match-range` | 24,028 | 24,029 | +1 | +0.004% | 24028 24028 24028 (0.6 s; others 0 in 1) | 24029 24029 24029 (0.6 s; others 0 in 1) |  |
| `static-stale-range` | 24,497 | 24,498 | +1 | +0.004% | 24497 24497 24497 (0.6 s; others 0 in 1) | 24498 24498 24498 (0.6 s; others 0 in 1) |  |
| `static-match-range-pass` | 24,208 | 24,209 | +1 | +0.004% | 24208 24208 24208 (0.6 s; others 0 in 1) | 24209 24209 24209 (0.6 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 25,156 | 25,157 | +1 | +0.004% | 25156 25156 25156 (0.7 s; others 0 in 1) | 25157 25157 25158 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 20,066 | 20,067 | +1 | +0.005% | 20066 20066 20066 (0.6 s; others 0 in 1) | 20067 20067 20067 (0.6 s; others 0 in 1) |  |
| `static-304-identity-pass` | 20,668 | 20,669 | +1 | +0.005% | 20668 20668 20668 (0.6 s; others 0 in 1) | 20669 20669 20669 (0.6 s; others 0 in 1) |  |
| `static-304-zstd` | 21,764 | 21,766 | +2 | +0.009% | 21764 21764 21764 (0.7 s; others 0 in 1) | 21766 21766 21766 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 23,043 | 23,043 | 0 | 0.000% | 23043 23043 23043 (0.6 s; others 0 in 1) | 23043 23043 23043 (0.6 s; others 0 in 1) |  |
| `screen-json` | 19,192 | 19,193 | +1 | +0.005% | 19192 19192 19192 (0.5 s; others 0 in 1) | 19193 19193 19193 (0.5 s; others 0 in 1) |  |
| `post-chunked` | 25,016 | 25,085 | +69 | +0.276% | 25016 25016 25016 (0.6 s; others 0 in 1) | 25084 25087 25085 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions` | 53,559 | 53,915 | +356 | +0.665% | 53560 53559 53559 (0.8 s; others 0 in 1) | 53915 53915 53915 (0.7 s; others 0 in 1) | over the budget |
| `get-10` | 16,015 | 16,016 | +1 | +0.006% | 16015 16015 16015 (0.5 s; others 0 in 1) | 16016 16016 16016 (0.5 s; others 0 in 1) |  |
| `options-star` | 15,204 | 15,221 | +17 | +0.112% | 15204 15204 15204 (0.5 s; others 0 in 1) | 15221 15221 15221 (0.6 s; others 0 in 1) |  |
| `connect-tunnel` | 21,193 | 21,190 | -3 | -0.014% | 21199 21193 21186 (1.9 s; others 131903 in 1; serving + others per window; warm/count watch frees: 21067205 + 131903; 240/1000, 21060823 + 131902; 240/1000, 21054378 + 131903; 240/1000) | 21206 21190 21187 (1.9 s; others 132143 in 1; serving + others per window; warm/count watch frees: 21073533 + 132143; 240/1000, 21057632 + 132142; 240/1000, 21054417 + 132143; 240/1000) |  |
| `connect-portless` | 21,296 | 21,313 | +17 | +0.080% | 21315 21296 21296 (1.9 s; others 131903 in 1; serving + others per window; warm/count watch frees: 21182724 + 131903; 240/1000, 21164439 + 131903; 240/1000, 21164405 + 131903; 240/1000) | 21332 21309 21313 (1.9 s; others 132143 in 1; serving + others per window; warm/count watch frees: 21199579 + 132142; 240/1000, 21177276 + 132143; 240/1000, 21180395 + 132143; 240/1000) |  |
| `empty-leading-lines` | 14,852 | 14,899 | +47 | +0.316% | 14870 14852 14851 (4.1 s; others 138950 in 1; serving + others per window; warm/count watch frees: 14731483 + 138950; 240/1000, 14712972 + 138908; 240/1000, 14712412 + 138865; 240/1000) | 14910 14899 14899 (4.1 s; others 139148 in 1; serving + others per window; warm/count watch frees: 14770737 + 139104; 240/1000, 14759889 + 139105; 240/1000, 14759591 + 139148; 240/1000) |  |
| `long-method-head` | 22,549 | 22,598 | +49 | +0.217% | 22559 22549 22547 (4.2 s; others 131689 in 1; serving + others per window; warm/count watch frees: 22427466 + 131689; 240/1000, 22417151 + 131645; 240/1000, 22415082 + 131688; 240/1000) | 22612 22598 22593 (4.1 s; others 131885 in 1; serving + others per window; warm/count watch frees: 22480287 + 131885; 240/1000, 22466559 + 131842; 240/1000, 22460729 + 131885; 240/1000) |  |
| `short-method-head` | 15,603 | 15,646 | +43 | +0.276% | 15611 15603 15599 (4.1 s; others 131645 in 1; serving + others per window; warm/count watch frees: 15479046 + 131645; 240/1000, 15471219 + 131645; 240/1000, 15467109 + 131602; 240/1000) | 15669 15646 15643 (4.1 s; others 131928 in 1; serving + others per window; warm/count watch frees: 15536735 + 131885; 240/1000, 15514226 + 131928; 240/1000, 15511233 + 131842; 240/1000) |  |
| `post-long-many-fields` (per connection) | 49,899 | 49,915 | +16 | +0.032% | 49882 49922 49899 (5.2 s; others 159445 in 1; serving + others per window; warm/count watch frees: 49724945 + 156616; 240/1000, 49762321 + 159402; 240/1000, 49739214 + 159445; 240/1000) | 49870 49915 49991 (5.2 s; others 159714 in 1; serving + others per window; warm/count watch frees: 49713448 + 156899; 240/1000, 49758579 + 156892; 240/1000, 49831651 + 159714; 240/1000) |  |
| `post-long-method-byte` (per connection) | 49,905 | 49,972 | +67 | +0.134% | 49929 49905 49852 (5.3 s; others 159439 in 1; serving + others per window; warm/count watch frees: 49769783 + 159439; 240/1000, 49747935 + 156732; 240/1000, 49695800 + 156687; 240/1000) | 49991 49972 49935 (5.2 s; others 156978 in 1; serving + others per window; warm/count watch frees: 49834382 + 156929; 240/1000, 49815245 + 156978; 240/1000, 49778160 + 156943; 240/1000) |  |
| `many-request-fields` | 32,658 | 32,701 | +43 | +0.132% | 32658 32658 32656 (4.1 s; others 138907 in 1; serving + others per window; warm/count watch frees: 32519099 + 138907; 240/1000, 32519028 + 138907; 240/1000, 32517044 + 138864; 240/1000) | 32712 32701 32700 (4.1 s; others 139147 in 1; serving + others per window; warm/count watch frees: 32573028 + 139147; 240/1000, 32562111 + 139147; 240/1000, 32561132 + 139104; 240/1000) |  |
| `unstaged-any-long-split` | 31,637 | 31,637 | 0 | 0.000% | 31637 31637 31637 (3.8 s; others 1024 in 1) | 31637 31637 31637 (3.8 s; others 1024 in 1) |  |
| `close` | 23,779 | 23,775 | -4 | -0.017% | 23786 23779 23773 (1.9 s; others 132705 in 1; serving + others per window; warm/count watch frees: 23653575 + 132704; 240/1000, 23646307 + 132704; 240/1000, 23640539 + 132705; 240/1000) | 23795 23775 23772 (1.9 s; others 132945 in 1; serving + others per window; warm/count watch frees: 23662392 + 132944; 240/1000, 23641798 + 132945; 240/1000, 23639269 + 132945; 240/1000) |  |
| `switch` | 39,075 | 39,079 | +4 | +0.010% | 39094 39075 39075 (2.0 s; others 132618 in 1; serving + others per window; warm/count watch frees: 38961718 + 132618; 240/1000, 38942567 + 132607; 240/1000, 38942561 + 132607; 240/1000) | 39101 39076 39079 (2.0 s; others 132858 in 1; serving + others per window; warm/count watch frees: 38968011 + 132858; 240/1000, 38942690 + 132847; 240/1000, 38945889 + 132847; 240/1000) |  |
| `get-log` | 15,574 | 15,575 | +1 | +0.006% | 15574 15574 15573 (0.5 s; others 0 in 1) | 15575 15575 15575 (0.5 s; others 0 in 1) |  |
| `get-own` | 13,412 | 13,413 | +1 | +0.007% | 13412 13412 13412 (0.5 s; others 0 in 1) | 13413 13413 13413 (0.5 s; others 0 in 1) |  |
| `post-own` | 15,521 | 15,522 | +1 | +0.006% | 15521 15521 15521 (0.6 s; others 0 in 1) | 15522 15522 15522 (0.6 s; others 0 in 1) |  |
| `unstaged-own` | 10,124 | 10,124 | 0 | 0.000% | 10124 10124 10124 (0.5 s; others 0 in 1) | 10124 10124 10123 (0.5 s; others 0 in 1) |  |
| `pipeline-own` | 8,993 | 8,993 | 0 | 0.000% | 8994 8993 8993 (0.5 s; others 0 in 1) | 8993 8993 8993 (0.5 s; others 0 in 1) |  |
| `get-browser-own` | 19,754 | 19,755 | +1 | +0.005% | 19754 19754 19754 (0.6 s; others 0 in 1) | 19755 19755 19755 (0.5 s; others 0 in 1) |  |
| `page-browser-own` | 212,179 | 212,291 | +112 | +0.053% | 212179 212179 212179 (0.9 s; others 0 in 1) | 212291 212291 212291 (0.9 s; others 256 in 1) |  |
| `unstaged-any-long-own` | 23,144 | 23,144 | 0 | 0.000% | 23144 23144 23144 (0.6 s; others 0 in 1) | 23144 23144 23144 (0.5 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,637 | 31,638 | +1 | +0.003% | 31637 31637 31638 (3.8 s; others 1024 in 1) | 31638 31638 31638 (4.0 s; others 1024 in 1) |  |
| `post-chunked-own` | 25,016 | 25,087 | +71 | +0.284% | 25016 25016 25016 (0.6 s; others 0 in 1) | 25087 25087 25084 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 53,560 | 53,915 | +355 | +0.663% | 53560 53560 53560 (0.8 s; others 0 in 1) | 53915 53915 53915 (0.7 s; others 0 in 1) | over the budget |
| `close-own` | 23,776 | 23,775 | -1 | -0.004% | 23793 23776 23770 (1.9 s; others 132705 in 1; serving + others per window; warm/count watch frees: 23659952 + 132704; 240/1000, 23643774 + 132704; 240/1000, 23637580 + 132705; 240/1000) | 23787 23775 23772 (1.9 s; others 132945 in 1; serving + others per window; warm/count watch frees: 23653726 + 132944; 240/1000, 23642420 + 132945; 240/1000, 23638578 + 132945; 240/1000) |  |
| `switch-own` | 39,076 | 39,082 | +6 | +0.015% | 39091 39076 39075 (2.0 s; others 132618 in 1; serving + others per window; warm/count watch frees: 38958557 + 132618; 240/1000, 38943225 + 132607; 240/1000, 38942558 + 132607; 240/1000) | 39102 39073 39082 (2.0 s; others 132858 in 1; serving + others per window; warm/count watch frees: 38969102 + 132858; 240/1000, 38940390 + 132847; 240/1000, 38949150 + 132847; 240/1000) |  |
| `get-10-own` | 16,015 | 16,017 | +2 | +0.012% | 16015 16015 16016 (0.6 s; others 0 in 1) | 16017 16017 16017 (0.6 s; others 0 in 1) |  |
| `options-star-own` | 15,205 | 15,221 | +16 | +0.105% | 15205 15204 15205 (0.8 s; others 0 in 1) | 15221 15221 15221 (0.5 s; others 0 in 1) |  |
| `connect-tunnel-own` | 21,189 | 21,198 | +9 | +0.042% | 21202 21189 21189 (1.9 s; others 131904 in 1; serving + others per window; warm/count watch frees: 21070150 + 131902; 240/1000, 21056709 + 131903; 240/1000, 21056697 + 131904; 240/1000) | 21206 21198 21183 (2.0 s; others 132153 in 1; serving + others per window; warm/count watch frees: 21074167 + 132143; 240/1000, 21066322 + 132153; 240/1000, 21051225 + 132144; 240/1000) |  |
| `connect-portless-own` | 21,299 | 21,315 | +16 | +0.075% | 21316 21299 21296 (1.9 s; others 131913 in 1; serving + others per window; warm/count watch frees: 21184289 + 131913; 240/1000, 21166770 + 131902; 240/1000, 21164404 + 131903; 240/1000) | 21332 21313 21315 (2.0 s; others 132143 in 1; serving + others per window; warm/count watch frees: 21200265 + 132142; 240/1000, 21180456 + 132143; 240/1000, 21182723 + 132142; 240/1000) |  |
| `empty-leading-lines-own` | 14,853 | 14,902 | +49 | +0.330% | 14863 14853 14850 (4.1 s; others 138908 in 1; serving + others per window; warm/count watch frees: 14724311 + 138907; 240/1000, 14714467 + 138864; 240/1000, 14710617 + 138908; 240/1000) | 14919 14902 14899 (4.1 s; others 139191 in 1; serving + others per window; warm/count watch frees: 14780116 + 139191; 240/1000, 14763062 + 139105; 240/1000, 14759927 + 139148; 240/1000) |  |
| `long-method-head-own` | 22,555 | 22,595 | +40 | +0.177% | 22571 22555 22542 (4.1 s; others 131645 in 1; serving + others per window; warm/count watch frees: 22438996 + 131645; 240/1000, 22423433 + 131602; 240/1000, 22410700 + 131645; 240/1000) | 22612 22595 22593 (4.2 s; others 131886 in 1; serving + others per window; warm/count watch frees: 22479753 + 131886; 240/1000, 22462840 + 131885; 240/1000, 22461285 + 131885; 240/1000) |  |
| `short-method-head-own` | 15,601 | 15,647 | +46 | +0.295% | 15597 15601 15601 (4.1 s; others 131687 in 1; serving + others per window; warm/count watch frees: 15465568 + 131687; 240/1000, 15469335 + 131645; 240/1000, 15469776 + 131645; 240/1000) | 15649 15644 15647 (4.1 s; others 131928 in 1; serving + others per window; warm/count watch frees: 15517152 + 131885; 240/1000, 15512072 + 131928; 240/1000, 15514915 + 131842; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 49,913 | 49,962 | +49 | +0.098% | 49927 49913 49855 (5.2 s; others 156745 in 1; serving + others per window; warm/count watch frees: 49770047 + 156732; 240/1000, 49756474 + 156660; 240/1000, 49697851 + 156745; 240/1000) | 49980 49962 49960 (5.2 s; others 156979 in 1; serving + others per window; warm/count watch frees: 49823254 + 156929; 240/1000, 49805106 + 156979; 240/1000, 49802663 + 156971; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 49,905 | 49,966 | +61 | +0.122% | 49905 49911 49851 (5.2 s; others 159439 in 1; serving + others per window; warm/count watch frees: 49747953 + 156732; 240/1000, 49751632 + 159439; 240/1000, 49694367 + 156659; 240/1000) | 49974 49966 49929 (5.3 s; others 156901 in 1; serving + others per window; warm/count watch frees: 49816995 + 156901; 240/1000, 49809506 + 156891; 240/1000, 49772338 + 156862; 240/1000) |  |
| `many-request-fields-own` | 32,656 | 32,708 | +52 | +0.159% | 32671 32656 32656 (4.2 s; others 138950 in 1; serving + others per window; warm/count watch frees: 32531897 + 138907; 240/1000, 32516733 + 138950; 240/1000, 32517550 + 138908; 240/1000) | 32716 32708 32702 (4.1 s; others 139147 in 1; serving + others per window; warm/count watch frees: 32577227 + 139147; 240/1000, 32568836 + 139147; 240/1000, 32563202 + 139147; 240/1000) |  |
| `json-compressed-own` | 103,372 | 103,373 | +1 | +0.001% | 103372 103372 103373 (0.7 s; others 0 in 1) | 103374 103373 103373 (0.7 s; others 0 in 1) |  |
| `get-handed-own` | 13,412 | 13,413 | +1 | +0.007% | 13412 13412 13412 (0.5 s; others 0 in 1) | 13413 13413 13413 (0.5 s; others 0 in 1) |  |
| `get-10-log-own` | 18,251 | 18,252 | +1 | +0.005% | 18251 18251 18251 (0.5 s; others 0 in 1) | 18252 18252 18252 (0.7 s; others 0 in 1) |  |
| `reset-own` | 24,011 | 24,016 | +5 | +0.021% | 24013 24011 24010 (3.1 s; others 155086 in 1; serving + others per window; warm/count watch frees: 23858903 + 154279; 240/1000, 23856222 + 155086; 240/1000, 23855083 + 155068; 240/1000) | 24022 24006 24016 (3.0 s; others 161624 in 1; serving + others per window; warm/count watch frees: 23860606 + 161580; 240/1000, 23851637 + 154512; 240/1000, 23854727 + 161624; 240/1000) |  |
| `unsendable-head-own` | 17,113 | 17,119 | +6 | +0.035% | 17126 17113 17113 (1.9 s; others 131037 in 1; serving + others per window; warm/count watch frees: 16994497 + 131036; 240/1000, 16981546 + 131037; 240/1000, 16981663 + 131037; 240/1000) | 17119 17121 17118 (1.9 s; others 131277 in 1; serving + others per window; warm/count watch frees: 16988127 + 131276; 240/1000, 16989499 + 131277; 240/1000, 16987178 + 131277; 240/1000) |  |
| `quiet-timeout-own` | 30,071 | 30,362 | +291 | +0.968% | 30085 30063 30071 (7.2 s; others 319462 in 1; serving + others per window; warm/count watch frees: 29765964 + 319462; 240/1000, 29744186 + 318802; 240/1000, 29751655 + 319285; 240/1000) | 30364 30351 30362 (7.2 s; others 331002 in 1; serving + others per window; warm/count watch frees: 30034193 + 329792; 240/1000, 30020430 + 330154; 240/1000, 30030501 + 331002; 240/1000) | over the budget |
| `quiet-timeout-10-own` | 26,511 | 26,640 | +129 | +0.487% | 26522 26511 26506 (7.2 s; others 320821 in 1; serving + others per window; warm/count watch frees: 26201478 + 320821; 240/1000, 26191194 + 319559; 240/1000, 26186486 + 319358; 240/1000) | 26643 26640 26636 (7.1 s; others 329525 in 1; serving + others per window; warm/count watch frees: 26313483 + 329525; 240/1000, 26311280 + 328289; 240/1000, 26306953 + 329309; 240/1000) |  |
| `idle-feed-own` | 35,160 | 35,159 | -1 | -0.003% | 35160 35151 35173 (4.9 s; others 154252 in 1; serving + others per window; warm/count watch frees: 35024009 + 135763; 240/1000, 35015663 + 135719; 240/1000, 35018608 + 154252; 240/1000) | 35159 35172 35147 (4.6 s; others 156483 in 1; serving + others per window; warm/count watch frees: 35021348 + 137488; 240/1000, 35015229 + 156483; 240/1000, 35013522 + 133363; 240/1000) |  |
| `half-close-reply-own` | 29,507 | 29,562 | +55 | +0.186% | 29514 29507 29507 (2.2 s; others 132832 in 1; serving + others per window; warm/count watch frees: 29380745 + 132832; 240/1000, 29374214 + 132720; 240/1000, 29374203 + 132719; 240/1000) | 29571 29562 29560 (2.1 s; others 132955 in 1; serving + others per window; warm/count watch frees: 29438299 + 132955; 240/1000, 29428640 + 132955; 240/1000, 29427076 + 132955; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,397 | 26,574 | +177 | +0.671% | 26397 26397 26397 (task only; thread totals for context; 9.4 s; others 400454 in 1; serving + others per window; warm/count watch frees: 38972567 + 400454; 240/1000, 38948344 + 399621; 240/1000, 39054174 + 400251; 240/1000) | 26574 26574 26574 (task only; thread totals for context; 9.7 s; others 410212 in 1; serving + others per window; warm/count watch frees: 39178196 + 403022; 240/1000, 39188455 + 401277; 240/1000, 39287003 + 410212; 240/1000) | over the budget |
| `closing-drain-own` | 26,866 | 26,958 | +92 | +0.342% | 26866 26816 26889 (2.0 s; others 132704 in 1; serving + others per window; warm/count watch frees: 26733184 + 132704; 240/1000, 26683662 + 132704; 240/1000, 26756412 + 132704; 240/1000) | 26958 26931 26986 (2.0 s; others 132944 in 1; serving + others per window; warm/count watch frees: 26824651 + 132944; 240/1000, 26798246 + 132944; 240/1000, 26853042 + 132944; 240/1000) |  |
| `body-reset-own` | 43,411 | 43,504 | +93 | +0.214% | 43411 43411 43411 (5.3 s; others 127611 in 1; serving + others per window; warm/count watch frees: 43283031 + 127575; 240/1000, 43283573 + 127611; 240/1000, 43283212 + 127579; 240/1000) | 43504 43504 43504 (5.3 s; others 127824 in 1; serving + others per window; warm/count watch frees: 43376032 + 127706; 240/1000, 43376007 + 127824; 240/1000, 43376083 + 127781; 240/1000) |  |
| `stalled-offer-own` (per connection) | 127,609 | 127,610 | +1 | +0.001% | 127655 127609 127595 (2.5 s; others 152222 in 1; serving + others per window; warm/count watch frees: 127502953 + 152154; 240/1000, 127457053 + 152198; 240/1000, 127442776 + 152222; 240/1000) | 127655 127610 127591 (2.4 s; others 152438 in 1; serving + others per window; warm/count watch frees: 127503011 + 152438; 240/1000, 127457864 + 152308; 240/1000, 127438662 + 152308; 240/1000) |  |
| `text-planned` | 9,766 | 9,767 | +1 | +0.010% | 9766 9766 9766 (0.5 s; others 0 in 1) | 9767 9767 9767 (0.5 s; others 0 in 1) |  |
| `text-planned-cookie` | 10,616 | 10,618 | +2 | +0.019% | 10616 10616 10617 (0.5 s; others 0 in 1) | 10617 10618 10618 (0.5 s; others 0 in 1) |  |
| `words-deadline` | 11,488 | 11,489 | +1 | +0.009% | 11488 11488 11488 (0.5 s; others 0 in 1) | 11489 11489 11489 (0.5 s; others 0 in 1) |  |
| `words-compression` | 10,530 | 10,531 | +1 | +0.009% | 10530 10530 10530 (0.5 s; others 0 in 1) | 10531 10531 10531 (0.5 s; others 0 in 1) |  |
| `words-origins` | 9,761 | 9,762 | +1 | +0.010% | 9761 9761 9761 (0.6 s; others 0 in 1) | 9762 9762 9762 (0.5 s; others 0 in 1) |  |
| `words-error-pages` | 14,531 | 14,532 | +1 | +0.007% | 14531 14531 14531 (0.5 s; others 0 in 1) | 14532 14532 14532 (0.5 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,550 | 6,550 | 0 | 0.000% | 6550 6550 6550 (0.5 s; others 0 in 1) | 6550 6550 6550 (0.5 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,969 | 10,970 | +1 | +0.009% | 10969 10969 10969 (0.6 s; others 0 in 1) | 10970 10970 10970 (0.6 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,681 | 7,681 | 0 | 0.000% | 7681 7681 7681 (0.5 s; others 0 in 1) | 7681 7681 7681 (0.6 s; others 0 in 1) |  |
| `text`, 16 at a time | 12,357 | 12,357 | 0 | 0.000% | 12356 12357 12357 (0.5 s; others 0 in 1) | 12357 12357 12357 (0.5 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,550 | 6,550 | 0 | 0.000% | 6550 6550 6550 (0.5 s; others 0 in 1) | 6550 6550 6550 (0.5 s; others 0 in 1) |  |

### Allocations per request or connection

| Case | Base | Head | Difference | Percent | Base's calls | Head's calls | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `post` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `post-absolute` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `pipeline` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `text` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `page` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 15,000 frees | 15,000 and 15,000 frees |  |
| `page-public` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees | 19,000 and 19,000 frees |  |
| `prefill-f32` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 15,000 frees | 15,000 and 15,000 frees |  |
| `prefill-f32-exact` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 15,000 frees | 15,000 and 15,000 frees |  |
| `prefill-f64` | 15.00 | 15.00 | 0 in 1,000 | 0.00% | 15,000 and 15,000 frees | 15,000 and 15,000 frees |  |
| `get-browser` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `text-browser` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `page-browser` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees | 18,000 and 18,000 frees |  |
| `get-any` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `get-any-last` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any-last` | 6.00 | 6.00 | 0 in 1,000 | 0.00% | 6,000 and 6,000 frees | 6,000 and 6,000 frees |  |
| `unstaged-any-name` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any-long` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any-encoded` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any-short` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-subdomain` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-fields` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged-hsts` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `pipeline-hsts` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `media` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `media-stream` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees | 18,000 and 18,000 frees |  |
| `json` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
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
| `cookie-path` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 18,000 frees | 19,000 and 18,000 frees |  |
| `redirect-target` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 14,000 frees | 16,000 and 14,000 frees |  |
| `rebuilt-json` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `static-get` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `static-range` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `static-match-range` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `static-stale-range` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees | 16,000 and 16,000 frees |  |
| `static-match-range-pass` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `static-match-unsatisfiable` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees | 16,000 and 16,000 frees |  |
| `static-304-identity` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 12,000 frees | 13,000 and 12,000 frees |  |
| `static-304-identity-pass` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 13,000 frees | 14,000 and 13,000 frees |  |
| `static-304-zstd` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 12,000 frees | 13,000 and 12,000 frees |  |
| `static-304-zstd-pass` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `screen-json` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 11,000 frees | 11,000 and 11,000 frees |  |
| `post-chunked` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 11,000 frees | 14,000 and 11,000 frees |  |
| `post-chunked-extensions` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 11,000 frees | 14,000 and 11,000 frees |  |
| `get-10` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `options-star` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields` (per connection) | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte` (per connection) | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unstaged-any-long-split` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `close` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch` | 31.00 | 31.00 | 0 in 1,000 | 0.00% | 31,000 and 29,000 frees (allocations/frees: serving 31,000/28,000, others 0/1,000; warm/count watch frees 240/1000) | 31,000 and 29,000 frees (allocations/frees: serving 31,000/28,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-log` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `get-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `post-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `pipeline-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `get-browser-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `page-browser-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees | 18,000 and 18,000 frees |  |
| `unstaged-any-long-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `unstaged-any-long-split-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `post-chunked-own` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 11,000 frees | 14,000 and 11,000 frees |  |
| `post-chunked-extensions-own` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 11,000 frees | 14,000 and 11,000 frees |  |
| `close-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch-own` | 31.00 | 31.00 | 0 in 1,000 | 0.00% | 31,000 and 29,000 frees (allocations/frees: serving 31,000/28,000, others 0/1,000; warm/count watch frees 240/1000) | 31,000 and 29,000 frees (allocations/frees: serving 31,000/28,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-10-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `options-star-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `json-compressed-own` | 11.00 | 11.00 | 0 in 1,000 | 0.00% | 11,000 and 6,000 frees | 11,000 and 6,000 frees |  |
| `get-handed-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `get-10-log-own` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `reset-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unsendable-head-own` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-own` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-10-own` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `idle-feed-own` | 28.00 | 28.00 | 0 in 1,000 | 0.00% | 28,000 and 27,000 frees (allocations/frees: serving 28,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 28,000 and 27,000 frees (allocations/frees: serving 28,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `half-close-reply-own` | 25.00 | 25.00 | 0 in 1,000 | 0.00% | 25,000 and 25,000 frees (allocations/frees: serving 25,000/24,000, others 0/1,000; warm/count watch frees 240/1000) | 25,000 and 25,000 frees (allocations/frees: serving 25,000/24,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `abandoned-upload-cap-own` | 28.00 | 28.00 | 0 in 1,000 | 0.00% | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `closing-drain-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) | 20,000 and 20,000 frees (allocations/frees: serving 20,000/19,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `body-reset-own` | 34.00 | 34.00 | 0 in 1,000 | 0.00% | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `stalled-offer-own` (per connection) | 141.00 | 141.00 | 0 in 1,000 | 0.00% | 141,000 and 139,000 frees (allocations/frees: serving 141,000/138,000, others 0/1,000; warm/count watch frees 240/1000) | 141,000 and 139,000 frees (allocations/frees: serving 141,000/138,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `text-planned` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `text-planned-cookie` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-deadline` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-compression` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-origins` | 5.00 | 5.00 | 0 in 1,000 | 0.00% | 5,000 and 5,000 frees | 5,000 and 5,000 frees |  |
| `words-error-pages` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |

### Memory idle connections hold

Each run's growth in allocator live bytes over its 5,000 connections, with resident growth in bytes in parentheses. Only live growth decides: a rise is allowed up to the larger of base's three span and four pages.

| Reading | Base's median | Head's median | Difference | Percent | Allowed | Base's runs | Head's runs | Rule |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| after one request | 31,978,400 | 31,978,400 | 0 | 0.00% | 16,384 | 31,978,400 (32,399,360) 31,978,400 (32,399,360) 31,978,400 (32,399,360) | 31,978,400 (32,399,360) 31,978,400 (32,399,360) 31,978,400 (32,399,360) |  |
| after three of a browser's requests | 35,978,400 | 35,978,400 | 0 | 0.00% | 16,384 | 35,978,400 (36,458,496) 35,978,400 (36,462,592) 35,978,400 (36,462,592) | 35,978,400 (36,462,592) 35,978,400 (36,458,496) 35,978,400 (36,462,592) |  |
| before any byte | 22,621,024 | 22,621,024 | 0 | 0.00% | 16,384 | 22,623,072 (10,063,872) 22,621,024 (10,059,776) 22,621,024 (10,059,776) | 22,621,024 (10,059,776) 22,621,024 (10,059,776) 22,621,024 (10,059,776) |  |
| after one request, own_http1 on | 31,978,400 | 31,978,400 | 0 | 0.00% | 16,384 | 31,978,400 (32,399,360) 31,978,400 (32,399,360) 31,978,400 (32,395,264) | 31,978,400 (32,395,264) 31,978,400 (32,395,264) 31,978,400 (32,399,360) |  |
| after three of a browser's requests, own_http1 on | 35,978,400 | 35,978,400 | 0 | 0.00% | 16,384 | 35,978,400 (36,462,592) 35,978,400 (36,462,592) 35,978,400 (36,462,592) | 35,978,400 (36,462,592) 35,978,400 (36,458,496) 35,978,400 (36,462,592) |  |
| before any byte, own_http1 on | 22,623,072 | 22,623,072 | 0 | 0.00% | 16,384 | 22,621,024 (10,059,776) 22,623,072 (10,063,872) 22,623,072 (10,063,872) | 22,623,072 (10,063,872) 22,623,072 (10,063,872) 22,623,072 (10,063,872) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10395648 before, 42795008 after, 32399360 grown, in 4096-byte pages)
base, after one request, run 2: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10440704 before, 42840064 after, 32399360 grown, in 4096-byte pages)
base, after one request, run 3: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10252288 before, 42651648 after, 32399360 grown, in 4096-byte pages)
head, after one request, run 1: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10461184 before, 42860544 after, 32399360 grown, in 4096-byte pages)
head, after one request, run 2: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10387456 before, 42786816 after, 32399360 grown, in 4096-byte pages)
head, after one request, run 3: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10293248 before, 42692608 after, 32399360 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 35978400 live bytes; resident 7292 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10428416 before, 46886912 after, 36458496 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10416128 before, 46878720 after, 36462592 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10399744 before, 46862336 after, 36462592 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10539008 before, 47001600 after, 36462592 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 35978400 live bytes; resident 7292 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10321920 before, 46780416 after, 36458496 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10518528 before, 46981120 after, 36462592 grown, in 4096-byte pages)
base, before any byte, run 1: 22623072 live bytes; resident 2013 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10248192 before, 20312064 after, 10063872 grown, in 4096-byte pages)
base, before any byte, run 2: 22621024 live bytes; resident 2012 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10362880 before, 20422656 after, 10059776 grown, in 4096-byte pages)
base, before any byte, run 3: 22621024 live bytes; resident 2012 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10379264 before, 20439040 after, 10059776 grown, in 4096-byte pages)
head, before any byte, run 1: 22621024 live bytes; resident 2012 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10317824 before, 20377600 after, 10059776 grown, in 4096-byte pages)
head, before any byte, run 2: 22621024 live bytes; resident 2012 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10342400 before, 20402176 after, 10059776 grown, in 4096-byte pages)
head, before any byte, run 3: 22621024 live bytes; resident 2012 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10526720 before, 20586496 after, 10059776 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10334208 before, 42733568 after, 32399360 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10366976 before, 42766336 after, 32399360 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 31978400 live bytes; resident 6479 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10313728 before, 42708992 after, 32395264 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 31978400 live bytes; resident 6479 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10407936 before, 42803200 after, 32395264 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 31978400 live bytes; resident 6479 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10211328 before, 42606592 after, 32395264 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 31978400 live bytes; resident 6480 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10403840 before, 42803200 after, 32399360 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10334208 before, 46796800 after, 36462592 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10362880 before, 46825472 after, 36462592 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10379264 before, 46841856 after, 36462592 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10326016 before, 46788608 after, 36462592 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 35978400 live bytes; resident 7292 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10403840 before, 46862336 after, 36458496 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 35978400 live bytes; resident 7293 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10293248 before, 46755840 after, 36462592 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 22621024 live bytes; resident 2012 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10366976 before, 20426752 after, 10059776 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 22623072 live bytes; resident 2013 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10227712 before, 20291584 after, 10063872 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 22623072 live bytes; resident 2013 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10362880 before, 20426752 after, 10063872 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 22623072 live bytes; resident 2013 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10506240 before, 20570112 after, 10063872 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 22623072 live bytes; resident 2013 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10375168 before, 20439040 after, 10063872 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 22623072 live bytes; resident 2013 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10457088 before, 20520960 after, 10063872 grown, in 4096-byte pages)
```
