## What a request costs: `ebbf6e5f9` against `f739eadf1`

**Does not pass as counted:** `pipeline`, 16 at a time runs 34 more instructions a request than base's 6,507, over the budget of 32 (+0.5%). Read from the description: `Request path: counted`, at line 1. By CONTRIBUTING.md (Pull requests, item 2.1) the change is then measured: the description says `Request path: measured`, gives what the measured way asks, and keeps these counts.

Both builds give the same answer, byte for byte with `Date` and non-static `ETag` masked, in all 100 slots (78 distinct configurations).

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 14,789 | 14,789 | 0 | 0.000% | 14789 14789 14789 (0.6 s; others 0 in 1) | 14789 14789 14789 (0.6 s; others 0 in 1) |  |
| `post` | 16,864 | 16,864 | 0 | 0.000% | 16864 16864 16864 (0.6 s; others 0 in 1) | 16864 16864 16864 (0.7 s; others 0 in 1) |  |
| `post-absolute` | 19,488 | 19,488 | 0 | 0.000% | 19488 19488 19488 (0.6 s; others 0 in 1) | 19488 19488 19488 (0.7 s; others 0 in 1) |  |
| `unstaged` | 10,291 | 10,291 | 0 | 0.000% | 10291 10291 10292 (0.5 s; others 0 in 1) | 10292 10291 10291 (0.6 s; others 0 in 1) |  |
| `pipeline` | 8,950 | 8,950 | 0 | 0.000% | 8950 8950 8950 (0.6 s; others 0 in 1) | 8950 8950 8950 (0.6 s; others 0 in 1) |  |
| `text` | 14,807 | 14,807 | 0 | 0.000% | 14807 14807 14806 (0.7 s; others 0 in 1) | 14807 14807 14807 (0.7 s; others 0 in 1) |  |
| `page` | 30,986 | 30,986 | 0 | 0.000% | 30986 30986 30986 (0.6 s; others 0 in 1) | 30986 30986 30986 (0.7 s; others 0 in 1) |  |
| `page-public` | 33,353 | 33,350 | -3 | -0.009% | 33353 33353 33353 (0.6 s; others 0 in 1) | 33350 33350 33350 (0.6 s; others 0 in 1) |  |
| `prefill-f32` | 23,307 | 23,305 | -2 | -0.009% | 23307 23307 23306 (0.7 s; others 0 in 1) | 23305 23306 23305 (0.7 s; others 0 in 1) |  |
| `prefill-f32-exact` | 23,346 | 23,345 | -1 | -0.004% | 23346 23346 23346 (0.7 s; others 0 in 1) | 23345 23345 23345 (0.7 s; others 0 in 1) |  |
| `prefill-f64` | 24,136 | 24,135 | -1 | -0.004% | 24136 24136 24136 (0.7 s; others 0 in 1) | 24135 24135 24135 (0.6 s; others 0 in 1) |  |
| `get-browser` | 20,015 | 20,017 | +2 | +0.010% | 20015 20015 20016 (0.6 s; others 0 in 1) | 20017 20017 20017 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,744 | 22,744 | 0 | 0.000% | 22744 22744 22743 (0.6 s; others 0 in 1) | 22744 22744 22744 (0.6 s; others 0 in 1) |  |
| `page-browser` | 209,212 | 209,222 | +10 | +0.005% | 209212 209211 209212 (0.9 s; others 0 in 1) | 209223 209222 209222 (0.8 s; others 0 in 1) |  |
| `get-any` | 14,707 | 14,707 | 0 | 0.000% | 14707 14707 14707 (0.6 s; others 0 in 1) | 14707 14707 14707 (0.6 s; others 0 in 1) |  |
| `unstaged-any` | 10,210 | 10,210 | 0 | 0.000% | 10210 10210 10210 (0.7 s; others 0 in 1) | 10210 10211 10210 (0.6 s; others 0 in 1) |  |
| `get-any-last` | 20,166 | 20,167 | +1 | +0.005% | 20166 20166 20166 (0.6 s; others 0 in 1) | 20167 20167 20167 (0.6 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,476 | 15,477 | +1 | +0.006% | 15476 15476 15476 (0.6 s; others 0 in 1) | 15476 15477 15477 (0.5 s; others 0 in 1) |  |
| `unstaged-any-name` | 10,359 | 10,359 | 0 | 0.000% | 10359 10359 10359 (0.6 s; others 0 in 1) | 10359 10359 10359 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 23,301 | 23,301 | 0 | 0.000% | 23301 23301 23301 (0.6 s; others 0 in 1) | 23301 23301 23301 (0.6 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,445 | 23,445 | 0 | 0.000% | 23445 23445 23445 (0.6 s; others 0 in 1) | 23445 23445 23445 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 10,226 | 10,226 | 0 | 0.000% | 10226 10226 10226 (0.7 s; others 0 in 1) | 10226 10226 10227 (0.5 s; others 0 in 1) |  |
| `unstaged-subdomain` | 10,366 | 10,366 | 0 | 0.000% | 10367 10366 10366 (0.7 s; others 0 in 1) | 10366 10366 10366 (0.6 s; others 0 in 1) |  |
| `media` | 14,450 | 14,450 | 0 | 0.000% | 14450 14450 14450 (0.7 s; others 0 in 1) | 14450 14450 14450 (0.5 s; others 0 in 1) |  |
| `media-stream` | 16,970 | 16,969 | -1 | -0.006% | 16970 16970 16969 (0.7 s; others 0 in 1) | 16969 16969 16970 (0.7 s; others 0 in 1) |  |
| `json` | 14,945 | 14,945 | 0 | 0.000% | 14944 14945 14945 (0.6 s; others 0 in 1) | 14945 14945 14945 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 9,611 | 9,611 | 0 | 0.000% | 9611 9611 9611 (0.7 s; others 0 in 1) | 9611 9611 9611 (0.7 s; others 0 in 1) |  |
| `json-read-curl` | 11,280 | 11,280 | 0 | 0.000% | 11280 11280 11280 (0.7 s; others 0 in 1) | 11280 11280 11280 (0.6 s; others 0 in 1) |  |
| `json-read-nginx` | 12,370 | 12,369 | -1 | -0.008% | 12370 12370 12369 (0.7 s; others 0 in 1) | 12369 12369 12369 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 18,248 | 18,249 | +1 | +0.005% | 18248 18248 18248 (0.6 s; others 0 in 1) | 18249 18249 18249 (0.6 s; others 0 in 1) |  |
| `json-read-browser` | 21,156 | 21,157 | +1 | +0.005% | 21156 21156 21156 (0.7 s; others 0 in 1) | 21157 21157 21158 (0.5 s; others 0 in 1) |  |
| `json-read-corten` | 21,171 | 21,172 | +1 | +0.005% | 21172 21171 21171 (0.7 s; others 0 in 1) | 21172 21172 21172 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 17,983 | 17,984 | +1 | +0.006% | 17984 17983 17983 (0.7 s; others 0 in 1) | 17984 17983 17984 (0.6 s; others 0 in 1) |  |
| `json-read-api-key` | 16,180 | 16,179 | -1 | -0.006% | 16180 16180 16180 (0.5 s; others 0 in 1) | 16179 16179 16179 (0.6 s; others 0 in 1) |  |
| `json-read-wide` | 21,857 | 21,857 | 0 | 0.000% | 21857 21857 21857 (0.6 s; others 0 in 1) | 21857 21857 21857 (0.6 s; others 0 in 1) |  |
| `cookie-path` | 18,874 | 18,875 | +1 | +0.005% | 18874 18874 18875 (0.5 s; others 0 in 1) | 18875 18875 18875 (0.6 s; others 0 in 1) |  |
| `redirect-target` | 20,261 | 20,260 | -1 | -0.005% | 20261 20261 20261 (0.6 s; others 0 in 1) | 20261 20260 20260 (0.5 s; others 0 in 1) |  |
| `rebuilt-json` | 15,500 | 15,500 | 0 | 0.000% | 15500 15500 15500 (0.6 s; others 0 in 1) | 15500 15500 15500 (0.5 s; others 0 in 1) |  |
| `static-get` | 20,928 | 20,929 | +1 | +0.005% | 20928 20928 20928 (0.7 s; others 0 in 1) | 20930 20929 20929 (0.7 s; others 0 in 1) |  |
| `static-range` | 22,408 | 22,408 | 0 | 0.000% | 22408 22408 22408 (0.6 s; others 0 in 1) | 22408 22408 22408 (0.6 s; others 0 in 1) |  |
| `static-match-range` | 23,746 | 23,746 | 0 | 0.000% | 23746 23746 23746 (0.7 s; others 0 in 1) | 23746 23746 23746 (0.6 s; others 0 in 1) |  |
| `static-stale-range` | 24,232 | 24,232 | 0 | 0.000% | 24232 24232 24232 (0.6 s; others 0 in 1) | 24232 24232 24232 (0.6 s; others 0 in 1) |  |
| `static-match-range-pass` | 23,933 | 23,933 | 0 | 0.000% | 23933 23933 23933 (0.7 s; others 0 in 1) | 23933 23933 23933 (0.6 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 24,889 | 24,888 | -1 | -0.004% | 24889 24889 24889 (0.6 s; others 0 in 1) | 24888 24888 24889 (0.6 s; others 0 in 1) |  |
| `static-304-identity` | 19,861 | 19,861 | 0 | 0.000% | 19861 19861 19861 (0.5 s; others 0 in 1) | 19861 19861 19861 (0.5 s; others 0 in 1) |  |
| `static-304-identity-pass` | 20,476 | 20,476 | 0 | 0.000% | 20476 20476 20476 (0.6 s; others 0 in 1) | 20476 20476 20476 (0.5 s; others 0 in 1) |  |
| `static-304-zstd` | 21,551 | 21,551 | 0 | 0.000% | 21551 21551 21551 (0.6 s; others 0 in 1) | 21551 21551 21551 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,816 | 22,825 | +9 | +0.039% | 22816 22816 22816 (0.7 s; others 0 in 1) | 22825 22825 22825 (0.6 s; others 0 in 1) |  |
| `screen-json` | 19,704 | 19,704 | 0 | 0.000% | 19704 19704 19704 (0.6 s; others 0 in 1) | 19704 19704 19704 (0.5 s; others 0 in 1) |  |
| `post-chunked` | 26,357 | 26,358 | +1 | +0.004% | 26357 26356 26357 (0.6 s; others 0 in 1) | 26358 26358 26358 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 54,350 | 54,350 | 0 | 0.000% | 54350 54350 54349 (0.7 s; others 0 in 1) | 54350 54350 54350 (0.6 s; others 0 in 1) |  |
| `get-10` | 17,102 | 17,103 | +1 | +0.006% | 17102 17102 17103 (0.6 s; others 0 in 1) | 17103 17103 17103 (0.7 s; others 0 in 1) |  |
| `options-star` | 15,016 | 15,016 | 0 | 0.000% | 15017 15016 15016 (0.6 s; others 0 in 1) | 15016 15016 15016 (0.6 s; others 0 in 1) |  |
| `connect-tunnel` | 21,342 | 21,348 | +6 | +0.028% | 21359 21341 21342 (1.8 s; others 130332 in 1; serving + others per window; warm/count watch frees: 21229076 + 130331; 240/1000, 21211033 + 130332; 240/1000, 21211903 + 130332; 240/1000) | 21358 21340 21348 (1.8 s; others 130332 in 1; serving + others per window; warm/count watch frees: 21227635 + 130331; 240/1000, 21209605 + 130332; 240/1000, 21218135 + 130332; 240/1000) |  |
| `connect-portless` | 21,477 | 21,467 | -10 | -0.047% | 21489 21466 21477 (1.9 s; others 130331 in 1; serving + others per window; warm/count watch frees: 21358192 + 130331; 240/1000, 21335612 + 130331; 240/1000, 21346479 + 130330; 240/1000) | 21493 21467 21453 (1.9 s; others 130332 in 1; serving + others per window; warm/count watch frees: 21362188 + 130331; 240/1000, 21337009 + 130332; 240/1000, 21323010 + 130332; 240/1000) |  |
| `empty-leading-lines` | 14,783 | 14,797 | +14 | +0.095% | 14779 14783 14787 (4.1 s; others 138470 in 1; serving + others per window; warm/count watch frees: 14648506 + 130733; 240/1000, 14652058 + 130728; 240/1000, 14648546 + 138470; 240/1000) | 14811 14791 14797 (4.1 s; others 138633 in 1; serving + others per window; warm/count watch frees: 14680120 + 130775; 240/1000, 14652440 + 138470; 240/1000, 14658085 + 138633; 240/1000) |  |
| `long-method-head` | 22,489 | 22,487 | -2 | -0.009% | 22489 22496 22489 (4.1 s; others 130871 in 1; serving + others per window; warm/count watch frees: 22359440 + 129224; 240/1000, 22364631 + 130871; 240/1000, 22357898 + 130635; 240/1000) | 22498 22487 22473 (4.0 s; others 129222 in 1; serving + others per window; warm/count watch frees: 22369698 + 128150; 240/1000, 22357857 + 129136; 240/1000, 22344103 + 129222; 240/1000) |  |
| `short-method-head` | 15,533 | 15,534 | +1 | +0.006% | 15542 15533 15520 (4.0 s; others 129178 in 1; serving + others per window; warm/count watch frees: 15413891 + 128107; 240/1000, 15403839 + 129178; 240/1000, 15391733 + 128064; 240/1000) | 15536 15531 15534 (4.0 s; others 130635 in 1; serving + others per window; warm/count watch frees: 15408258 + 128193; 240/1000, 15400796 + 130635; 240/1000, 15405222 + 129222; 240/1000) |  |
| `post-long-many-fields` (per connection) | 50,917 | 50,948 | +31 | +0.061% | 50917 50913 50988 (5.5 s; others 157582 in 1; serving + others per window; warm/count watch frees: 50759793 + 157293; 240/1000, 50755732 + 157285; 240/1000, 50830142 + 157582; 240/1000) | 51069 50891 50948 (5.8 s; others 169147 in 1; serving + others per window; warm/count watch frees: 50900338 + 169147; 240/1000, 50733895 + 157371; 240/1000, 50789248 + 158900; 240/1000) |  |
| `post-long-method-byte` (per connection) | 50,905 | 50,921 | +16 | +0.031% | 50905 50897 50908 (5.2 s; others 157358 in 1; serving + others per window; warm/count watch frees: 50748053 + 157358; 240/1000, 50754272 + 142624; 240/1000, 50750984 + 157328; 240/1000) | 50925 50921 50902 (5.0 s; others 157379 in 1; serving + others per window; warm/count watch frees: 50768069 + 157379; 240/1000, 50763685 + 157249; 240/1000, 50744797 + 157371; 240/1000) |  |
| `many-request-fields` | 32,584 | 32,583 | -1 | -0.003% | 32591 32584 32584 (4.0 s; others 130771 in 1; serving + others per window; warm/count watch frees: 32460534 + 130733; 240/1000, 32452775 + 130771; 240/1000, 32453340 + 130745; 240/1000) | 32593 32583 32581 (4.1 s; others 130775 in 1; serving + others per window; warm/count watch frees: 32461993 + 130775; 240/1000, 32452280 + 130771; 240/1000, 32450348 + 130771; 240/1000) |  |
| `unstaged-any-long-split` | 31,713 | 31,712 | -1 | -0.003% | 31713 31713 31712 (3.7 s; others 972 in 1) | 31712 31712 31713 (3.6 s; others 972 in 1) |  |
| `close` | 23,984 | 23,979 | -5 | -0.021% | 23999 23979 23984 (2.1 s; others 132029 in 1; serving + others per window; warm/count watch frees: 23867049 + 132028; 240/1000, 23846760 + 132029; 240/1000, 23852172 + 132027; 240/1000) | 23997 23979 23972 (1.8 s; others 132029 in 1; serving + others per window; warm/count watch frees: 23864593 + 132028; 240/1000, 23846758 + 132029; 240/1000, 23840297 + 132029; 240/1000) |  |
| `switch` | 39,275 | 39,264 | -11 | -0.028% | 39617 39275 39258 (2.4 s; others 131990 in 1; serving + others per window; warm/count watch frees: 39489327 + 127757; 240/1000, 39143209 + 131990; 240/1000, 39125988 + 131952; 240/1000) | 39296 39264 39257 (1.9 s; others 131942 in 1; serving + others per window; warm/count watch frees: 39163781 + 131942; 240/1000, 39132305 + 131942; 240/1000, 39125146 + 131942; 240/1000) |  |
| `get-log` | 15,880 | 15,879 | -1 | -0.006% | 15879 15880 15880 (0.5 s; others 0 in 1) | 15880 15879 15879 (0.5 s; others 0 in 1) |  |
| `get-own` | 14,789 | 14,789 | 0 | 0.000% | 14789 14789 14789 (0.6 s; others 0 in 1) | 14789 14789 14789 (0.7 s; others 0 in 1) |  |
| `post-own` | 16,864 | 16,864 | 0 | 0.000% | 16864 16864 16864 (0.7 s; others 0 in 1) | 16864 16864 16864 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 10,292 | 10,292 | 0 | 0.000% | 10291 10292 10292 (0.6 s; others 0 in 1) | 10291 10292 10292 (0.7 s; others 0 in 1) |  |
| `pipeline-own` | 8,950 | 8,950 | 0 | 0.000% | 8950 8950 8950 (0.7 s; others 0 in 1) | 8950 8950 8950 (0.6 s; others 0 in 1) |  |
| `get-browser-own` | 20,016 | 20,016 | 0 | 0.000% | 20016 20016 20015 (0.7 s; others 0 in 1) | 20017 20016 20016 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 209,212 | 209,222 | +10 | +0.005% | 209212 209211 209212 (1.0 s; others 243 in 1) | 209222 209223 209222 (1.0 s; others 243 in 1) |  |
| `unstaged-any-long-own` | 23,301 | 23,301 | 0 | 0.000% | 23301 23301 23301 (0.6 s; others 0 in 1) | 23301 23301 23301 (0.7 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,713 | 31,712 | -1 | -0.003% | 31713 31713 31712 (3.8 s; others 972 in 1) | 31712 31712 31713 (3.6 s; others 972 in 1) |  |
| `post-chunked-own` | 26,357 | 26,358 | +1 | +0.004% | 26357 26357 26357 (0.7 s; others 0 in 1) | 26358 26358 26358 (0.7 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 54,349 | 54,350 | +1 | +0.002% | 54349 54349 54349 (0.7 s; others 0 in 1) | 54350 54350 54351 (0.7 s; others 0 in 1) |  |
| `close-own` | 23,983 | 23,988 | +5 | +0.021% | 24018 23979 23983 (1.9 s; others 132029 in 1; serving + others per window; warm/count watch frees: 23885964 + 132028; 240/1000, 23847457 + 132029; 240/1000, 23851355 + 132029; 240/1000) | 24008 23988 23972 (1.9 s; others 132029 in 1; serving + others per window; warm/count watch frees: 23875507 + 132028; 240/1000, 23856226 + 132029; 240/1000, 23840289 + 132029; 240/1000) |  |
| `switch-own` | 39,258 | 39,263 | +5 | +0.013% | 39275 39258 39257 (1.9 s; others 131942 in 1; serving + others per window; warm/count watch frees: 39143184 + 131942; 240/1000, 39126017 + 131942; 240/1000, 39125158 + 131942; 240/1000) | 39284 39263 39258 (2.1 s; others 131952 in 1; serving + others per window; warm/count watch frees: 39151787 + 131952; 240/1000, 39131267 + 131942; 240/1000, 39126008 + 131942; 240/1000) |  |
| `get-10-own` | 17,103 | 17,103 | 0 | 0.000% | 17103 17103 17103 (0.7 s; others 0 in 1) | 17103 17103 17102 (0.6 s; others 0 in 1) |  |
| `options-star-own` | 15,016 | 15,017 | +1 | +0.007% | 15017 15016 15016 (0.7 s; others 0 in 1) | 15017 15017 15017 (0.7 s; others 0 in 1) |  |
| `connect-tunnel-own` | 21,343 | 21,348 | +5 | +0.023% | 21358 21343 21333 (1.8 s; others 130332 in 1; serving + others per window; warm/count watch frees: 21227615 + 130331; 240/1000, 21212791 + 130332; 240/1000, 21202446 + 130332; 240/1000) | 21349 21348 21345 (1.9 s; others 130341 in 1; serving + others per window; warm/count watch frees: 21218206 + 130341; 240/1000, 21217344 + 130332; 240/1000, 21214172 + 130332; 240/1000) |  |
| `connect-portless-own` | 21,472 | 21,463 | -9 | -0.042% | 21487 21472 21465 (1.9 s; others 130332 in 1; serving + others per window; warm/count watch frees: 21356739 + 130331; 240/1000, 21341882 + 130330; 240/1000, 21334732 + 130332; 240/1000) | 21481 21463 21457 (1.8 s; others 130332 in 1; serving + others per window; warm/count watch frees: 21350487 + 130331; 240/1000, 21332458 + 130332; 240/1000, 21326169 + 130332; 240/1000) |  |
| `empty-leading-lines-own` | 14,786 | 14,801 | +15 | +0.101% | 14798 14784 14786 (4.0 s; others 130729 in 1; serving + others per window; warm/count watch frees: 14667511 + 130685; 240/1000, 14653629 + 130685; 240/1000, 14655207 + 130729; 240/1000) | 14820 14780 14801 (4.1 s; others 138471 in 1; serving + others per window; warm/count watch frees: 14689278 + 130819; 240/1000, 14649363 + 130728; 240/1000, 14662635 + 138471; 240/1000) |  |
| `long-method-head-own` | 22,490 | 22,491 | +1 | +0.004% | 22506 22490 22485 (4.0 s; others 129181 in 1; serving + others per window; warm/count watch frees: 22377179 + 129181; 240/1000, 22361262 + 129135; 240/1000, 22356144 + 129136; 240/1000) | 22491 22474 22492 (3.9 s; others 129222 in 1; serving + others per window; warm/count watch frees: 22363071 + 128150; 240/1000, 22344667 + 129222; 240/1000, 22362722 + 129222; 240/1000) |  |
| `short-method-head-own` | 15,536 | 15,540 | +4 | +0.026% | 15536 15538 15533 (4.0 s; others 130678 in 1; serving + others per window; warm/count watch frees: 15408258 + 128150; 240/1000, 15407266 + 130678; 240/1000, 15403568 + 129178; 240/1000) | 15542 15540 15530 (4.0 s; others 129178 in 1; serving + others per window; warm/count watch frees: 15413963 + 128107; 240/1000, 15410936 + 129178; 240/1000, 15400653 + 129135; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 50,896 | 50,908 | +12 | +0.024% | 50883 50896 50909 (4.9 s; others 157378 in 1; serving + others per window; warm/count watch frees: 50726088 + 157371; 240/1000, 50739002 + 157378; 240/1000, 50751428 + 157364; 240/1000) | 50908 50914 50908 (5.0 s; others 157371 in 1; serving + others per window; warm/count watch frees: 50765655 + 142420; 240/1000, 50756315 + 157371; 240/1000, 50750796 + 157292; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 50,909 | 50,893 | -16 | -0.031% | 50909 50915 50900 (5.0 s; others 157336 in 1; serving + others per window; warm/count watch frees: 50751824 + 157336; 240/1000, 50757458 + 157328; 240/1000, 50743078 + 157328; 240/1000) | 50891 50910 50893 (5.0 s; others 157371 in 1; serving + others per window; warm/count watch frees: 50734056 + 157371; 240/1000, 50752360 + 157371; 240/1000, 50735899 + 157285; 240/1000) |  |
| `many-request-fields-own` | 32,598 | 32,582 | -16 | -0.049% | 32595 32606 32598 (4.1 s; others 138675 in 1; serving + others per window; warm/count watch frees: 32464053 + 130775; 240/1000, 32467166 + 138675; 240/1000, 32466775 + 130770; 240/1000) | 32604 32582 32580 (4.1 s; others 130771 in 1; serving + others per window; warm/count watch frees: 32473404 + 130771; 240/1000, 32451206 + 130685; 240/1000, 32449508 + 130728; 240/1000) |  |
| `get-handed-own` | 14,791 | 14,790 | -1 | -0.007% | 14791 14791 14791 (0.7 s; others 0 in 1) | 14790 14790 14790 (0.6 s; others 0 in 1) |  |
| `get-10-log-own` | 18,269 | 18,269 | 0 | 0.000% | 18269 18269 18269 (0.6 s; others 0 in 1) | 18269 18269 18269 (0.6 s; others 0 in 1) |  |
| `reset-own` | 25,268 | 25,267 | -1 | -0.004% | 25268 25287 25261 (2.9 s; others 158692 in 1; serving + others per window; warm/count watch frees: 25136422 + 131379; 240/1000, 25128496 + 158689; 240/1000, 25102079 + 158692; 240/1000) | 25266 25295 25267 (2.9 s; others 157248 in 1; serving + others per window; warm/count watch frees: 25134649 + 131381; 240/1000, 25137788 + 157209; 240/1000, 25109783 + 157248; 240/1000) |  |
| `unsendable-head-own` | 17,336 | 17,347 | +11 | +0.063% | 17350 17335 17336 (1.9 s; others 130287 in 1; serving + others per window; warm/count watch frees: 17220073 + 130287; 240/1000, 17205147 + 130286; 240/1000, 17205991 + 130084; 240/1000) | 17347 17361 17332 (2.1 s; others 130334 in 1; serving + others per window; warm/count watch frees: 17216919 + 130287; 240/1000, 17230623 + 130334; 240/1000, 17201484 + 130296; 240/1000) |  |
| `quiet-timeout-own` | 29,888 | 29,884 | -4 | -0.013% | 29901 29880 29888 (7.1 s; others 308753 in 1; serving + others per window; warm/count watch frees: 29592363 + 308753; 240/1000, 29573298 + 306773; 240/1000, 29581104 + 306619; 240/1000) | 29896 29884 29883 (7.1 s; others 308426 in 1; serving + others per window; warm/count watch frees: 29587650 + 308426; 240/1000, 29576876 + 306954; 240/1000, 29575803 + 306751; 240/1000) |  |
| `quiet-timeout-10-own` | 26,381 | 26,380 | -1 | -0.004% | 26391 26381 26381 (7.2 s; others 310023 in 1; serving + others per window; warm/count watch frees: 26083391 + 307743; 240/1000, 26071395 + 310023; 240/1000, 26070900 + 309742; 240/1000) | 26385 26380 26376 (7.1 s; others 310166 in 1; serving + others per window; warm/count watch frees: 26075961 + 308635; 240/1000, 26069391 + 310166; 240/1000, 26068941 + 307516; 240/1000) |  |
| `half-close-reply-own` | 30,259 | 30,258 | -1 | -0.003% | 30277 30259 30258 (2.1 s; others 132038 in 1; serving + others per window; warm/count watch frees: 30144692 + 132028; 240/1000, 30127263 + 132028; 240/1000, 30125569 + 132038; 240/1000) | 30283 30258 30258 (2.1 s; others 132038 in 1; serving + others per window; warm/count watch frees: 30150575 + 132037; 240/1000, 30126280 + 132037; 240/1000, 30126348 + 132038; 240/1000) |  |
| `abandoned-upload-cap-own` | 36,533 | 36,507 | -26 | -0.071% | 36533 36459 36549 (8.0 s; others 356478 in 1; serving + others per window; warm/count watch frees: 36178962 + 354386; 240/1000, 36102259 + 356478; 240/1000, 36198177 + 350785; 240/1000) | 36803 36507 36507 (8.0 s; others 354444 in 1; serving + others per window; warm/count watch frees: 36450795 + 352279; 240/1000, 36152426 + 354444; 240/1000, 36152720 + 353859; 240/1000) |  |
| `closing-drain-own` | 27,066 | 27,022 | -44 | -0.163% | 27066 27073 27009 (1.9 s; others 132028 in 1; serving + others per window; warm/count watch frees: 26933690 + 132028; 240/1000, 26940475 + 132028; 240/1000, 26876801 + 132028; 240/1000) | 27078 27022 26871 (2.1 s; others 132038 in 1; serving + others per window; warm/count watch frees: 26946132 + 132028; 240/1000, 26890132 + 132028; 240/1000, 26739263 + 132038; 240/1000) |  |
| `body-reset-own` | 43,534 | 43,533 | -1 | -0.002% | 43534 43534 43531 (5.3 s; others 126376 in 1; serving + others per window; warm/count watch frees: 43407289 + 126283; 240/1000, 43407228 + 126376; 240/1000, 43404979 + 126207; 240/1000) | 43535 43533 43532 (5.2 s; others 128144 in 1; serving + others per window; warm/count watch frees: 43407166 + 128144; 240/1000, 43407199 + 126290; 240/1000, 43405404 + 126362; 240/1000) |  |
| `stalled-offer-own` (per connection) | 130,972 | 130,977 | +5 | +0.004% | 131022 130972 130932 (2.4 s; others 165014 in 1; serving + others per window; warm/count watch frees: 130856543 + 165014; 240/1000, 130813847 + 158136; 240/1000, 130797825 + 134314; 240/1000) | 131025 130977 130966 (2.4 s; others 158251 in 1; serving + others per window; warm/count watch frees: 130867228 + 158251; 240/1000, 130818742 + 158179; 240/1000, 130807727 + 158179; 240/1000) |  |
| `text-planned` | 9,979 | 9,980 | +1 | +0.010% | 9979 9979 9979 (0.6 s; others 0 in 1) | 9980 9980 9980 (0.7 s; others 0 in 1) |  |
| `text-planned-cookie` | 15,048 | 15,048 | 0 | 0.000% | 15048 15048 15049 (0.7 s; others 0 in 1) | 15048 15048 15049 (0.8 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,507 | 6,541 | +34 | +0.523% | 6493 6507 6541 (0.6 s; others 0 in 1) | 6541 6541 6541 (0.7 s; others 0 in 1) | over the budget |
| `get`, 16 at a time | 12,382 | 12,382 | 0 | 0.000% | 12382 12382 12382 (0.7 s; others 0 in 1) | 12382 12382 12383 (0.7 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,886 | 7,884 | -2 | -0.025% | 7886 7886 7886 (0.6 s; others 0 in 1) | 7867 7884 7886 (0.7 s; others 0 in 1) |  |
| `text`, 16 at a time | 12,400 | 12,399 | -1 | -0.008% | 12400 12400 12400 (0.7 s; others 0 in 1) | 12399 12399 12399 (0.6 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,541 | 6,542 | +1 | +0.015% | 6541 6541 6541 (0.6 s; others 0 in 1) | 6541 6542 6542 (0.6 s; others 0 in 1) |  |

### Allocations per request or connection

| Case | Base | Head | Difference | Percent | Base's calls | Head's calls | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `post` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `post-absolute` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `unstaged` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `pipeline` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `text` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `page` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees | 17,000 and 17,000 frees |  |
| `page-public` | 21.00 | 21.00 | 0 in 1,000 | 0.00% | 21,000 and 21,000 frees | 21,000 and 21,000 frees |  |
| `prefill-f32` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees | 17,000 and 17,000 frees |  |
| `prefill-f32-exact` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees | 17,000 and 17,000 frees |  |
| `prefill-f64` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 17,000 frees | 17,000 and 17,000 frees |  |
| `get-browser` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `text-browser` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `page-browser` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees | 20,000 and 20,000 frees |  |
| `get-any` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `unstaged-any` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `get-any-last` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `unstaged-any-last` | 9.00 | 9.00 | 0 in 1,000 | 0.00% | 9,000 and 9,000 frees | 9,000 and 9,000 frees |  |
| `unstaged-any-name` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged-any-long` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged-any-encoded` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged-any-short` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged-subdomain` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `media` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `media-stream` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees | 18,000 and 18,000 frees |  |
| `json` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `json-read-host` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
| `json-read-curl` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
| `json-read-nginx` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `json-read-node` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `json-read-browser` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `json-read-corten` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `json-read-identity` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
| `json-read-api-key` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `json-read-wide` | 13.00 | 13.00 | 0 in 1,000 | 0.00% | 13,000 and 13,000 frees | 13,000 and 13,000 frees |  |
| `cookie-path` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 18,000 frees | 19,000 and 18,000 frees |  |
| `redirect-target` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 16,000 frees | 18,000 and 16,000 frees |  |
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
| `screen-json` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees | 16,000 and 16,000 frees |  |
| `post-chunked` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 15,000 frees | 18,000 and 15,000 frees |  |
| `post-chunked-extensions` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 15,000 frees | 18,000 and 15,000 frees |  |
| `get-10` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `options-star` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields` (per connection) | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte` (per connection) | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unstaged-any-long-split` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `close` | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch` | 34.00 | 34.00 | 0 in 1,000 | 0.00% | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-log` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `get-own` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `post-own` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `unstaged-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `pipeline-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees | 8,000 and 8,000 frees |  |
| `get-browser-own` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `page-browser-own` | 20.00 | 20.00 | 0 in 1,000 | 0.00% | 20,000 and 20,000 frees | 20,000 and 20,000 frees |  |
| `unstaged-any-long-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `unstaged-any-long-split-own` | 10.00 | 10.00 | 0 in 1,000 | 0.00% | 10,000 and 10,000 frees | 10,000 and 10,000 frees |  |
| `post-chunked-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 15,000 frees | 18,000 and 15,000 frees |  |
| `post-chunked-extensions-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 15,000 frees | 18,000 and 15,000 frees |  |
| `close-own` | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `switch-own` | 34.00 | 34.00 | 0 in 1,000 | 0.00% | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) | 34,000 and 32,000 frees (allocations/frees: serving 34,000/31,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-10-own` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `options-star-own` | 17.00 | 17.00 | 0 in 1,000 | 0.00% | 17,000 and 16,000 frees | 17,000 and 16,000 frees |  |
| `connect-tunnel-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `connect-portless-own` | 18.00 | 18.00 | 0 in 1,000 | 0.00% | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) | 18,000 and 18,000 frees (allocations/frees: serving 18,000/17,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `empty-leading-lines-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `long-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `short-method-head-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 29.00 | 29.00 | 0 in 1,000 | 0.00% | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) | 29,000 and 29,000 frees (allocations/frees: serving 29,000/28,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `many-request-fields-own` | 8.00 | 8.00 | 0 in 1,000 | 0.00% | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) | 8,000 and 8,000 frees (allocations/frees: serving 8,000/7,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `get-handed-own` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |
| `get-10-log-own` | 14.00 | 14.00 | 0 in 1,000 | 0.00% | 14,000 and 14,000 frees | 14,000 and 14,000 frees |  |
| `reset-own` | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `unsendable-head-own` | 19.00 | 19.00 | 0 in 1,000 | 0.00% | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) | 19,000 and 19,000 frees (allocations/frees: serving 19,000/18,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-own` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `quiet-timeout-10-own` | 27.00 | 27.00 | 0 in 1,000 | 0.00% | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) | 27,000 and 27,000 frees (allocations/frees: serving 27,000/26,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `half-close-reply-own` | 28.00 | 28.00 | 0 in 1,000 | 0.00% | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `abandoned-upload-cap-own` | 28.00 | 28.00 | 0 in 1,000 | 0.00% | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) | 28,000 and 28,000 frees (allocations/frees: serving 28,000/27,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `closing-drain-own` | 22.00 | 22.00 | 0 in 1,000 | 0.00% | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) | 22,000 and 22,000 frees (allocations/frees: serving 22,000/21,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `body-reset-own` | 36.00 | 36.00 | 0 in 1,000 | 0.00% | 36,000 and 34,000 frees (allocations/frees: serving 36,000/33,000, others 0/1,000; warm/count watch frees 240/1000) | 36,000 and 34,000 frees (allocations/frees: serving 36,000/33,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `stalled-offer-own` (per connection) | 173.00 | 173.00 | 0 in 1,000 | 0.00% | 173,000 and 171,000 frees (allocations/frees: serving 173,000/170,000, others 0/1,000; warm/count watch frees 240/1000) | 173,000 and 171,000 frees (allocations/frees: serving 173,000/170,000, others 0/1,000; warm/count watch frees 240/1000) |  |
| `text-planned` | 7.00 | 7.00 | 0 in 1,000 | 0.00% | 7,000 and 7,000 frees | 7,000 and 7,000 frees |  |
| `text-planned-cookie` | 12.00 | 12.00 | 0 in 1,000 | 0.00% | 12,000 and 12,000 frees | 12,000 and 12,000 frees |  |

### Memory idle connections hold

Each run's growth in allocator live bytes over its 5,000 connections, with resident growth in bytes in parentheses. Only live growth decides: a rise is allowed up to the larger of base's three span and four pages.

| Reading | Base's median | Head's median | Difference | Percent | Allowed | Base's runs | Head's runs | Rule |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| after one request | 31,978,400 | 31,978,400 | 0 | 0.00% | 16,384 | 31,978,400 (32,464,896) 31,978,400 (32,464,896) 31,978,400 (32,468,992) | 31,978,400 (32,464,896) 31,978,400 (32,460,800) 31,978,400 (32,464,896) |  |
| after three of a browser's requests | 35,978,400 | 35,978,400 | 0 | 0.00% | 16,384 | 35,978,400 (36,544,512) 35,978,400 (36,544,512) 35,978,400 (36,544,512) | 35,978,400 (36,544,512) 35,978,400 (36,544,512) 35,978,400 (36,544,512) |  |
| before any byte | 22,627,168 | 22,627,168 | 0 | 0.00% | 16,384 | 22,635,360 (10,141,696) 22,627,168 (10,129,408) 22,627,168 (10,153,984) | 22,627,168 (10,129,408) 22,627,168 (10,145,792) 22,627,168 (10,149,888) |  |
| after one request, own_http1 on | 31,978,400 | 31,978,400 | 0 | 0.00% | 16,384 | 31,978,400 (32,464,896) 31,978,400 (32,464,896) 31,978,400 (32,464,896) | 31,978,400 (32,460,800) 31,978,400 (32,464,896) 31,978,400 (32,464,896) |  |
| after three of a browser's requests, own_http1 on | 35,978,400 | 35,978,400 | 0 | 0.00% | 16,384 | 35,978,400 (36,544,512) 35,978,400 (36,544,512) 35,978,400 (36,544,512) | 35,978,400 (36,544,512) 35,978,400 (36,540,416) 35,978,400 (36,544,512) |  |
| before any byte, own_http1 on | 22,627,168 | 22,627,168 | 0 | 0.00% | 16,384 | 22,627,168 (10,117,120) 22,627,168 (10,149,888) 22,627,168 (10,153,984) | 22,627,168 (10,149,888) 22,627,168 (10,129,408) 22,627,168 (10,149,888) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9007104 before, 41472000 after, 32464896 grown, in 4096-byte pages)
base, after one request, run 2: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline, from 1 address; 8777728 before, 41242624 after, 32464896 grown, in 4096-byte pages)
base, after one request, run 3: 31978400 live bytes; resident 6494 bytes a connection (5000 that answered 1 pipeline, from 1 address; 8953856 before, 41422848 after, 32468992 grown, in 4096-byte pages)
head, after one request, run 1: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9089024 before, 41553920 after, 32464896 grown, in 4096-byte pages)
head, after one request, run 2: 31978400 live bytes; resident 6492 bytes a connection (5000 that answered 1 pipeline, from 1 address; 8871936 before, 41332736 after, 32460800 grown, in 4096-byte pages)
head, after one request, run 3: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline, from 1 address; 8900608 before, 41365504 after, 32464896 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9117696 before, 45662208 after, 36544512 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser, from 1 address; 8966144 before, 45510656 after, 36544512 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9068544 before, 45613056 after, 36544512 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser, from 1 address; 8892416 before, 45436928 after, 36544512 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser, from 1 address; 8986624 before, 45531136 after, 36544512 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser, from 1 address; 8990720 before, 45535232 after, 36544512 grown, in 4096-byte pages)
base, before any byte, run 1: 22635360 live bytes; resident 2028 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 8888320 before, 19030016 after, 10141696 grown, in 4096-byte pages)
base, before any byte, run 2: 22627168 live bytes; resident 2026 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 8880128 before, 19009536 after, 10129408 grown, in 4096-byte pages)
base, before any byte, run 3: 22627168 live bytes; resident 2031 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9035776 before, 19189760 after, 10153984 grown, in 4096-byte pages)
head, before any byte, run 1: 22627168 live bytes; resident 2026 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 8806400 before, 18935808 after, 10129408 grown, in 4096-byte pages)
head, before any byte, run 2: 22627168 live bytes; resident 2029 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 8839168 before, 18984960 after, 10145792 grown, in 4096-byte pages)
head, before any byte, run 3: 22627168 live bytes; resident 2030 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 8847360 before, 18997248 after, 10149888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 8802304 before, 41267200 after, 32464896 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 8777728 before, 41242624 after, 32464896 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 8921088 before, 41385984 after, 32464896 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 31978400 live bytes; resident 6492 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 8794112 before, 41254912 after, 32460800 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 8949760 before, 41414656 after, 32464896 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 31978400 live bytes; resident 6493 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 8912896 before, 41377792 after, 32464896 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9216000 before, 45760512 after, 36544512 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 8966144 before, 45510656 after, 36544512 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9072640 before, 45617152 after, 36544512 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9154560 before, 45699072 after, 36544512 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 35978400 live bytes; resident 7308 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 9150464 before, 45690880 after, 36540416 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 35978400 live bytes; resident 7309 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 8892416 before, 45436928 after, 36544512 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 22627168 live bytes; resident 2023 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 8945664 before, 19062784 after, 10117120 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 22627168 live bytes; resident 2030 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 8916992 before, 19066880 after, 10149888 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 22627168 live bytes; resident 2031 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 8953856 before, 19107840 after, 10153984 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 22627168 live bytes; resident 2030 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 8990720 before, 19140608 after, 10149888 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 22627168 live bytes; resident 2026 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 8916992 before, 19046400 after, 10129408 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 22627168 live bytes; resident 2030 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 8855552 before, 19005440 after, 10149888 grown, in 4096-byte pages)
```

### Runs that gave no figure

- `count-page.json` on base: `callgrind_control did not make the probe write dump 1` (taken again, and counted)
- `count-page.json` on base: `the probe closed the connection` (taken again, and counted)
- `count-page.json` on head: `the probe closed the connection` (taken again, and counted)
- `count-page.json` on head: `the probe stopped before it was ready:` (taken again, and counted)
- `count-page-public.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-D98YMx/run-XXXXXX'` (taken again, and counted)
- `count-page-public.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-InlyPe/run-XXXXXX'` (taken again, and counted)
- `count-page-public.json` on head: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-CkQ7BI/run-XXXXXX'` (taken again, and counted)
- `count-page-public.json` on head: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-vBtsCa/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-4UN5vl/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-V8x62M/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32.json` on head: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-VVPp2F/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32.json` on head: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-WlCsSh/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32-exact.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-DiTFxJ/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32-exact.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-wOtFQw/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32-exact.json` on head: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-9drg25/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f32-exact.json` on head: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-1JxDRD/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f64.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-Nqub2U/run-XXXXXX'` (taken again, and counted)
- `count-prefill-f64.json` on base: `ENOSPC: no space left on device, mkdtemp '/tmp/request-cost-juMifp/run-XXXXXX'` (taken again, and counted)
