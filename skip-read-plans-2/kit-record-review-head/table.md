## What a request costs: `7242a556d` against `46ac20be9`

**Declared measured: these counts are reported and decide nothing.** As counted they would pass. Read from the description: `Request path: measured`, at line 1.

The two builds answer differently in `page`, `page-prose`, `page-public`, `prefill-f32`, `prefill-f32-exact`, `prefill-f64`, `page-browser`, `page-browser-own`: a count of two builds that answer differently compares two different jobs, which the review weighs.

Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.

For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests, not just the refusal.

For `stalled-offer-own`, the instructions and allocations are per connection and include all 16 requests, not just the offer.

### Instructions per request or connection

| Case | Base | Head | Difference | Percent | Base's counts | Head's counts | Rule |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| `get` | 13,082 | 12,902 | -180 | -1.376% | 13082 13082 13082 (0.6 s; others 0 in 1) | 12902 12902 12902 (0.7 s; others 0 in 1) |  |
| `post` | 10,359 | 10,178 | -181 | -1.747% | 10359 10358 10359 (0.7 s; others 0 in 1) | 10179 10178 10178 (0.6 s; others 0 in 1) |  |
| `post-absolute` | 13,160 | 12,980 | -180 | -1.368% | 13160 13160 13160 (0.5 s; others 0 in 1) | 12980 12980 12980 (0.7 s; others 0 in 1) |  |
| `unstaged` | 9,952 | 9,772 | -180 | -1.809% | 9953 9952 9952 (0.7 s; others 0 in 1) | 9772 9772 9772 (0.7 s; others 0 in 1) |  |
| `pipeline` | 8,671 | 8,491 | -180 | -2.076% | 8671 8671 8671 (0.7 s; others 0 in 1) | 8491 8491 8491 (0.7 s; others 0 in 1) |  |
| `text` | 14,153 | 13,973 | -180 | -1.272% | 14153 14153 14153 (0.7 s; others 0 in 1) | 13973 13973 13973 (0.7 s; others 0 in 1) |  |
| `page` | 27,354 | 27,174 | -180 | -0.658% | 27354 27354 27354 (0.6 s; others 0 in 1) | 27174 27174 27174 (0.7 s; others 0 in 1) |  |
| `page-prose` | 19,529 | 19,349 | -180 | -0.922% | 19529 19529 19529 (0.6 s; others 0 in 1) | 19349 19349 19349 (0.6 s; others 0 in 1) |  |
| `page-public` | 32,036 | 31,856 | -180 | -0.562% | 32036 32036 32036 (0.7 s; others 0 in 1) | 31856 31856 31856 (0.6 s; others 0 in 1) |  |
| `prefill-f32` | 19,230 | 19,050 | -180 | -0.936% | 19230 19230 19230 (0.6 s; others 0 in 1) | 19050 19050 19050 (0.6 s; others 0 in 1) |  |
| `prefill-f32-exact` | 19,275 | 19,095 | -180 | -0.934% | 19275 19275 19275 (0.7 s; others 0 in 1) | 19095 19095 19096 (0.7 s; others 0 in 1) |  |
| `prefill-f64` | 20,093 | 19,914 | -179 | -0.891% | 20093 20094 20093 (0.6 s; others 0 in 1) | 19914 19914 19914 (0.7 s; others 0 in 1) |  |
| `get-browser` | 19,617 | 19,437 | -180 | -0.918% | 19617 19617 19617 (0.7 s; others 0 in 1) | 19437 19437 19436 (0.6 s; others 0 in 1) |  |
| `text-browser` | 22,219 | 22,039 | -180 | -0.810% | 22219 22219 22219 (0.6 s; others 0 in 1) | 22039 22039 22039 (0.6 s; others 0 in 1) |  |
| `page-browser` | 205,803 | 205,625 | -178 | -0.086% | 205803 205802 205803 (1.0 s; others 255 in 1) | 205625 205624 205625 (1.2 s; others 255 in 1) |  |
| `get-any` | 13,000 | 12,820 | -180 | -1.385% | 13000 13000 13000 (0.7 s; others 0 in 1) | 12820 12820 12820 (0.6 s; others 0 in 1) |  |
| `unstaged-any` | 9,870 | 9,690 | -180 | -1.824% | 9870 9870 9870 (0.7 s; others 0 in 1) | 9690 9690 9690 (0.6 s; others 0 in 1) |  |
| `get-any-last` | 19,795 | 19,615 | -180 | -0.909% | 19795 19795 19795 (0.7 s; others 0 in 1) | 19615 19615 19615 (0.5 s; others 0 in 1) |  |
| `unstaged-any-last` | 15,424 | 15,245 | -179 | -1.161% | 15424 15424 15425 (0.7 s; others 0 in 1) | 15245 15245 15245 (0.5 s; others 0 in 1) |  |
| `unstaged-any-name` | 10,015 | 9,835 | -180 | -1.797% | 10016 10015 10015 (0.7 s; others 0 in 1) | 9835 9835 9835 (0.6 s; others 0 in 1) |  |
| `unstaged-any-long` | 22,969 | 22,789 | -180 | -0.784% | 22969 22969 22969 (0.6 s; others 0 in 1) | 22789 22789 22790 (0.6 s; others 0 in 1) |  |
| `unstaged-any-encoded` | 23,114 | 22,934 | -180 | -0.779% | 23114 23113 23114 (0.7 s; others 0 in 1) | 22934 22934 22934 (0.7 s; others 0 in 1) |  |
| `unstaged-any-short` | 9,878 | 9,698 | -180 | -1.822% | 9878 9878 9878 (0.7 s; others 0 in 1) | 9698 9698 9698 (0.7 s; others 0 in 1) |  |
| `unstaged-subdomain` | 10,015 | 9,835 | -180 | -1.797% | 10015 10015 10015 (0.6 s; others 0 in 1) | 9835 9835 9835 (0.6 s; others 0 in 1) |  |
| `unstaged-fields` | 12,061 | 11,881 | -180 | -1.492% | 12061 12061 12061 (0.6 s; others 0 in 1) | 11881 11881 11881 (0.7 s; others 0 in 1) |  |
| `unstaged-hsts` | 9,328 | 9,148 | -180 | -1.930% | 9328 9328 9328 (0.6 s; others 0 in 1) | 9148 9148 9148 (0.6 s; others 0 in 1) |  |
| `pipeline-hsts` | 8,049 | 7,868 | -181 | -2.249% | 8048 8049 8049 (0.7 s; others 0 in 1) | 7869 7868 7868 (0.6 s; others 0 in 1) |  |
| `media` | 14,046 | 13,866 | -180 | -1.282% | 14046 14046 14046 (0.6 s; others 0 in 1) | 13866 13866 13866 (0.6 s; others 0 in 1) |  |
| `media-stream` | 16,374 | 16,194 | -180 | -1.099% | 16374 16374 16374 (0.6 s; others 0 in 1) | 16194 16194 16194 (0.5 s; others 0 in 1) |  |
| `json` | 14,409 | 14,230 | -179 | -1.242% | 14409 14409 14409 (0.6 s; others 0 in 1) | 14229 14230 14230 (0.6 s; others 0 in 1) |  |
| `json-prose` | 20,689 | 20,509 | -180 | -0.870% | 20689 20689 20689 (0.7 s; others 0 in 1) | 20509 20509 20509 (0.6 s; others 0 in 1) |  |
| `json-read-host` | 8,273 | 8,093 | -180 | -2.176% | 8274 8273 8273 (0.6 s; others 0 in 1) | 8093 8093 8093 (0.6 s; others 0 in 1) |  |
| `json-read-curl` | 9,118 | 8,939 | -179 | -1.963% | 9118 9118 9118 (0.6 s; others 0 in 1) | 8939 8939 8939 (0.6 s; others 0 in 1) |  |
| `json-read-nginx` | 9,864 | 9,684 | -180 | -1.825% | 9864 9864 9864 (0.6 s; others 0 in 1) | 9684 9684 9684 (0.6 s; others 0 in 1) |  |
| `json-read-node` | 11,109 | 10,929 | -180 | -1.620% | 11109 11109 11109 (0.7 s; others 0 in 1) | 10929 10929 10929 (0.6 s; others 0 in 1) |  |
| `json-read-node-auth` | 11,679 | 11,500 | -179 | -1.533% | 11679 11679 11679 (0.7 s; others 0 in 1) | 11499 11500 11500 (0.5 s; others 0 in 1) |  |
| `json-read-node-apikey` | 18,635 | 18,455 | -180 | -0.966% | 18635 18635 18634 (0.6 s; others 0 in 1) | 18454 18455 18455 (0.7 s; others 0 in 1) |  |
| `json-read-browser` | 12,727 | 12,547 | -180 | -1.414% | 12727 12727 12727 (0.5 s; others 0 in 1) | 12547 12547 12547 (0.7 s; others 0 in 1) |  |
| `json-read-corten` | 12,770 | 12,589 | -181 | -1.417% | 12769 12770 12770 (0.7 s; others 0 in 1) | 12589 12589 12590 (0.6 s; others 0 in 1) |  |
| `json-read-identity` | 12,490 | 12,310 | -180 | -1.441% | 12490 12490 12490 (0.7 s; others 0 in 1) | 12310 12310 12310 (0.7 s; others 0 in 1) |  |
| `json-read-browser-cookie` | 13,090 | 12,910 | -180 | -1.375% | 13090 13090 13090 (0.6 s; others 0 in 1) | 12910 12910 12910 (0.6 s; others 0 in 1) |  |
| `json-read-api-key` | 14,578 | 14,398 | -180 | -1.235% | 14578 14578 14578 (0.6 s; others 0 in 1) | 14398 14398 14398 (0.6 s; others 0 in 1) |  |
| `json-read-wide` | 15,524 | 15,344 | -180 | -1.159% | 15524 15524 15524 (0.7 s; others 0 in 1) | 15344 15344 15344 (0.6 s; others 0 in 1) |  |
| `json-write` | 10,693 | 10,513 | -180 | -1.683% | 10693 10693 10693 (0.7 s; others 0 in 1) | 10513 10513 10513 (0.6 s; others 0 in 1) |  |
| `json-write-origin` | 13,109 | 12,929 | -180 | -1.373% | 13108 13109 13109 (0.7 s; others 0 in 1) | 12929 12929 12929 (0.7 s; others 0 in 1) |  |
| `json-write-cross-site` | 18,305 | 18,124 | -181 | -0.989% | 18305 18305 18305 (0.7 s; others 0 in 1) | 18124 18124 18124 (0.7 s; others 0 in 1) |  |
| `json-write-cookie` | 11,033 | 10,854 | -179 | -1.622% | 11033 11033 11033 (0.6 s; others 0 in 1) | 10853 10854 10854 (0.6 s; others 0 in 1) |  |
| `json-write-api-key` | 17,541 | 17,361 | -180 | -1.026% | 17541 17540 17541 (0.7 s; others 0 in 1) | 17361 17361 17361 (0.7 s; others 0 in 1) |  |
| `json-write-browser` | 25,129 | 24,949 | -180 | -0.716% | 25130 25129 25129 (0.7 s; others 0 in 1) | 24949 24949 24949 (0.6 s; others 0 in 1) |  |
| `json-value` | 417,332 | 417,152 | -180 | -0.043% | 417332 417333 417332 (1.7 s; others 236 in 1) | 417152 417153 417152 (1.8 s; others 491 in 1) |  |
| `post-fields` | 17,319 | 17,139 | -180 | -1.039% | 17319 17319 17319 (0.7 s; others 0 in 1) | 17139 17139 17139 (0.6 s; others 0 in 1) |  |
| `post-api-key` | 17,567 | 17,387 | -180 | -1.025% | 17567 17567 17567 (0.7 s; others 0 in 1) | 17387 17387 17387 (0.7 s; others 0 in 1) |  |
| `post-coding` | 17,168 | 16,989 | -179 | -1.043% | 17168 17168 17169 (0.7 s; others 0 in 1) | 16989 16989 16989 (0.7 s; others 0 in 1) |  |
| `cookie-path` | 18,054 | 17,874 | -180 | -0.997% | 18054 18054 18054 (0.6 s; others 0 in 1) | 17874 17874 17874 (0.6 s; others 0 in 1) |  |
| `redirect-target` | 19,993 | 19,813 | -180 | -0.900% | 19993 19993 19993 (0.7 s; others 0 in 1) | 19813 19813 19813 (0.7 s; others 0 in 1) |  |
| `rebuilt-json` | 15,090 | 14,910 | -180 | -1.193% | 15090 15090 15090 (0.7 s; others 0 in 1) | 14910 14910 14910 (0.7 s; others 0 in 1) |  |
| `static-get` | 19,852 | 19,670 | -182 | -0.917% | 19852 19852 19852 (0.7 s; others 0 in 1) | 19670 19670 19670 (0.6 s; others 0 in 1) |  |
| `static-range` | 21,115 | 20,935 | -180 | -0.852% | 21115 21115 21115 (0.6 s; others 0 in 1) | 20935 20935 20935 (0.6 s; others 0 in 1) |  |
| `static-match-range` | 22,523 | 22,343 | -180 | -0.799% | 22523 22523 22523 (0.6 s; others 0 in 1) | 22344 22343 22343 (0.6 s; others 0 in 1) |  |
| `static-stale-range` | 22,548 | 22,368 | -180 | -0.798% | 22548 22548 22548 (0.6 s; others 0 in 1) | 22368 22368 22368 (0.7 s; others 0 in 1) |  |
| `static-match-range-pass` | 22,702 | 22,522 | -180 | -0.793% | 22702 22702 22702 (0.7 s; others 0 in 1) | 22522 22522 22522 (0.8 s; others 0 in 1) |  |
| `static-match-unsatisfiable` | 23,265 | 23,085 | -180 | -0.774% | 23265 23265 23265 (0.7 s; others 0 in 1) | 23085 23085 23085 (0.7 s; others 0 in 1) |  |
| `static-304-identity` | 18,430 | 18,250 | -180 | -0.977% | 18430 18430 18430 (0.7 s; others 0 in 1) | 18249 18250 18250 (0.6 s; others 0 in 1) |  |
| `static-304-identity-pass` | 19,044 | 18,864 | -180 | -0.945% | 19043 19044 19044 (0.6 s; others 0 in 1) | 18863 18864 18864 (0.7 s; others 0 in 1) |  |
| `static-304-zstd` | 20,211 | 20,031 | -180 | -0.891% | 20211 20211 20211 (0.6 s; others 0 in 1) | 20031 20032 20031 (0.6 s; others 0 in 1) |  |
| `static-304-zstd-pass` | 22,216 | 22,036 | -180 | -0.810% | 22216 22216 22216 (0.7 s; others 0 in 1) | 22036 22036 22036 (0.6 s; others 0 in 1) |  |
| `screen-json` | 18,738 | 18,558 | -180 | -0.961% | 18738 18738 18738 (0.7 s; others 0 in 1) | 18558 18558 18558 (0.7 s; others 0 in 1) |  |
| `post-chunked` | 19,295 | 19,305 | +10 | +0.052% | 19295 19295 19295 (0.6 s; others 0 in 1) | 19305 19305 19305 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions` | 46,103 | 46,141 | +38 | +0.082% | 46103 46103 46103 (0.8 s; others 0 in 1) | 46141 46141 46141 (0.6 s; others 0 in 1) |  |
| `get-10` | 15,140 | 14,960 | -180 | -1.189% | 15140 15140 15140 (0.7 s; others 0 in 1) | 14960 14960 14960 (0.6 s; others 0 in 1) |  |
| `options-star` | 15,083 | 14,903 | -180 | -1.193% | 15083 15083 15083 (0.7 s; others 0 in 1) | 14903 14903 14903 (0.6 s; others 0 in 1) |  |
| `connect-tunnel` | 20,433 | 20,237 | -196 | -0.959% | 20459 20433 20433 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20328505 + 130301; 240/1000, 20302882 + 130301; 240/1000, 20302815 + 130292; 240/1000) | 20247 20237 20224 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20116656 + 130291; 240/1000, 20107111 + 130301; 240/1000, 20093711 + 130301; 240/1000) |  |
| `connect-portless` | 20,594 | 20,399 | -195 | -0.947% | 20612 20594 20579 (2.0 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20481995 + 130301; 240/1000, 20463868 + 130291; 240/1000, 20448848 + 130292; 240/1000) | 20399 20396 20405 (2.1 s; others 130301 in 1; serving + others per window; warm/count watch frees: 20269014 + 130301; 240/1000, 20265701 + 130301; 240/1000, 20274480 + 130290; 240/1000) |  |
| `empty-leading-lines` | 14,663 | 14,655 | -8 | -0.055% | 14670 14663 14658 (4.1 s; others 137597 in 1; serving + others per window; warm/count watch frees: 14539260 + 130737; 240/1000, 14525076 + 137597; 240/1000, 14527279 + 130789; 240/1000) | 14674 14650 14655 (4.1 s; others 130734 in 1; serving + others per window; warm/count watch frees: 14542809 + 130734; 240/1000, 14519451 + 130734; 240/1000, 14524583 + 130734; 240/1000) |  |
| `long-method-head` | 22,344 | 22,349 | +5 | +0.022% | 22349 22341 22344 (4.1 s; others 128199 in 1; serving + others per window; warm/count watch frees: 22220746 + 128114; 240/1000, 22213286 + 128198; 240/1000, 22216044 + 128199; 240/1000) | 22366 22349 22346 (4.1 s; others 128199 in 1; serving + others per window; warm/count watch frees: 22238268 + 128199; 240/1000, 22220533 + 128199; 240/1000, 22217603 + 128199; 240/1000) |  |
| `short-method-head` | 15,405 | 15,404 | -1 | -0.006% | 15422 15393 15405 (4.0 s; others 128254 in 1; serving + others per window; warm/count watch frees: 15293869 + 128224; 240/1000, 15264846 + 128254; 240/1000, 15276707 + 128199; 240/1000) | 15408 15401 15404 (4.0 s; others 128199 in 1; serving + others per window; warm/count watch frees: 15279963 + 128198; 240/1000, 15272933 + 128199; 240/1000, 15276049 + 128144; 240/1000) |  |
| `post-long-many-fields` (per connection) | 44,702 | 44,712 | +10 | +0.022% | 44723 44702 44687 (5.2 s; others 153312 in 1; serving + others per window; warm/count watch frees: 44569415 + 153302; 240/1000, 44548681 + 153312; 240/1000, 44533622 + 153259; 240/1000) | 44727 44712 44696 (5.1 s; others 153294 in 1; serving + others per window; warm/count watch frees: 44573522 + 153075; 240/1000, 44558453 + 153294; 240/1000, 44542712 + 153134; 240/1000) |  |
| `post-long-method-byte` (per connection) | 44,711 | 44,715 | +4 | +0.009% | 44722 44669 44711 (5.0 s; others 153153 in 1; serving + others per window; warm/count watch frees: 44568951 + 153111; 240/1000, 44516124 + 153036; 240/1000, 44557974 + 153153; 240/1000) | 44744 44715 44715 (5.1 s; others 153276 in 1; serving + others per window; warm/count watch frees: 44590738 + 153056; 240/1000, 44561855 + 153170; 240/1000, 44561460 + 153276; 240/1000) |  |
| `many-request-fields` | 32,477 | 32,481 | +4 | +0.012% | 32471 32486 32477 (4.0 s; others 137748 in 1; serving + others per window; warm/count watch frees: 32340617 + 130738; 240/1000, 32355763 + 130678; 240/1000, 32338773 + 137748; 240/1000) | 32494 32481 32473 (4.2 s; others 137859 in 1; serving + others per window; warm/count watch frees: 32356127 + 137859; 240/1000, 32343312 + 137802; 240/1000, 32335228 + 137801; 240/1000) |  |
| `unstaged-any-long-split` | 31,457 | 31,277 | -180 | -0.572% | 31457 31457 31457 (3.8 s; others 1020 in 1) | 31277 31277 31277 (3.8 s; others 1020 in 1) |  |
| `close` | 23,038 | 22,837 | -201 | -0.872% | 23062 23038 23029 (2.0 s; others 130345 in 1; serving + others per window; warm/count watch frees: 22931769 + 130345; 240/1000, 22907335 + 130335; 240/1000, 22898660 + 130334; 240/1000) | 22853 22834 22837 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 22722838 + 130345; 240/1000, 22703828 + 130345; 240/1000, 22706912 + 130334; 240/1000) |  |
| `switch` | 37,164 | 36,961 | -203 | -0.546% | 37177 37164 37157 (2.0 s; others 136449 in 1; serving + others per window; warm/count watch frees: 37040628 + 136449; 240/1000, 37027160 + 136449; 240/1000, 37020805 + 136449; 240/1000) | 36979 36961 36954 (2.0 s; others 136458 in 1; serving + others per window; warm/count watch frees: 36842451 + 136448; 240/1000, 36824950 + 136458; 240/1000, 36817871 + 136449; 240/1000) |  |
| `get-log` | 15,219 | 15,039 | -180 | -1.183% | 15219 15219 15219 (0.7 s; others 0 in 1) | 15039 15039 15039 (0.5 s; others 0 in 1) |  |
| `get-own` | 13,082 | 12,902 | -180 | -1.376% | 13082 13082 13082 (0.7 s; others 0 in 1) | 12902 12902 12902 (0.7 s; others 0 in 1) |  |
| `post-own` | 10,358 | 10,178 | -180 | -1.738% | 10358 10358 10358 (0.7 s; others 0 in 1) | 10178 10178 10178 (0.7 s; others 0 in 1) |  |
| `unstaged-own` | 9,952 | 9,772 | -180 | -1.809% | 9952 9952 9952 (0.7 s; others 0 in 1) | 9773 9772 9772 (0.7 s; others 0 in 1) |  |
| `pipeline-own` | 8,671 | 8,491 | -180 | -2.076% | 8671 8671 8671 (0.6 s; others 0 in 1) | 8491 8491 8492 (0.7 s; others 0 in 1) |  |
| `get-browser-own` | 19,616 | 19,436 | -180 | -0.918% | 19616 19616 19616 (0.7 s; others 0 in 1) | 19436 19436 19436 (0.6 s; others 0 in 1) |  |
| `page-browser-own` | 205,803 | 205,625 | -178 | -0.086% | 205802 205803 205803 (0.9 s; others 0 in 1) | 205624 205625 205625 (1.0 s; others 255 in 1) |  |
| `unstaged-any-long-own` | 22,969 | 22,790 | -179 | -0.779% | 22969 22969 22969 (0.6 s; others 0 in 1) | 22789 22790 22790 (0.5 s; others 0 in 1) |  |
| `unstaged-any-long-split-own` | 31,457 | 31,277 | -180 | -0.572% | 31457 31457 31457 (3.9 s; others 1020 in 1) | 31277 31277 31277 (3.9 s; others 1020 in 1) |  |
| `post-chunked-own` | 19,296 | 19,306 | +10 | +0.052% | 19296 19296 19296 (0.7 s; others 0 in 1) | 19306 19306 19306 (0.6 s; others 0 in 1) |  |
| `post-chunked-extensions-own` | 46,103 | 46,141 | +38 | +0.082% | 46103 46103 46103 (0.7 s; others 0 in 1) | 46141 46141 46141 (0.8 s; others 0 in 1) |  |
| `close-own` | 23,042 | 22,836 | -206 | -0.894% | 23056 23037 23042 (1.8 s; others 130336 in 1; serving + others per window; warm/count watch frees: 22925457 + 130335; 240/1000, 22906433 + 130335; 240/1000, 22911331 + 130336; 240/1000) | 22859 22836 22836 (2.0 s; others 130345 in 1; serving + others per window; warm/count watch frees: 22728332 + 130345; 240/1000, 22706139 + 130334; 240/1000, 22705930 + 130336; 240/1000) |  |
| `switch-own` | 37,172 | 36,990 | -182 | -0.490% | 37198 37172 37171 (2.1 s; others 136459 in 1; serving + others per window; warm/count watch frees: 37061698 + 136459; 240/1000, 37035826 + 136449; 240/1000, 37034159 + 136459; 240/1000) | 36990 36958 37028 (2.0 s; others 136458 in 1; serving + others per window; warm/count watch frees: 36853636 + 136458; 240/1000, 36821094 + 136449; 240/1000, 36891397 + 136449; 240/1000) |  |
| `get-10-own` | 15,139 | 14,959 | -180 | -1.189% | 15139 15139 15139 (0.6 s; others 0 in 1) | 14959 14959 14959 (0.6 s; others 0 in 1) |  |
| `options-star-own` | 15,083 | 14,903 | -180 | -1.193% | 15083 15083 15083 (0.7 s; others 0 in 1) | 14903 14903 14903 (0.7 s; others 0 in 1) |  |
| `connect-tunnel-own` | 20,435 | 20,253 | -182 | -0.891% | 20440 20435 20424 (2.0 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20309218 + 130291; 240/1000, 20305178 + 130291; 240/1000, 20293362 + 130291; 240/1000) | 20241 20253 20298 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20110379 + 130291; 240/1000, 20123002 + 130291; 240/1000, 20168078 + 130292; 240/1000) |  |
| `connect-portless-own` | 20,595 | 20,398 | -197 | -0.957% | 20611 20591 20595 (1.9 s; others 130292 in 1; serving + others per window; warm/count watch frees: 20480381 + 130290; 240/1000, 20460657 + 130291; 240/1000, 20464682 + 130292; 240/1000) | 20417 20398 20384 (2.0 s; others 130291 in 1; serving + others per window; warm/count watch frees: 20286268 + 130291; 240/1000, 20267346 + 130291; 240/1000, 20254039 + 130290; 240/1000) |  |
| `empty-leading-lines-own` | 14,660 | 14,663 | +3 | +0.020% | 14675 14660 14650 (4.0 s; others 130792 in 1; serving + others per window; warm/count watch frees: 14544341 + 130792; 240/1000, 14528952 + 130734; 240/1000, 14519061 + 130734; 240/1000) | 14682 14656 14663 (4.0 s; others 130789 in 1; serving + others per window; warm/count watch frees: 14550830 + 130789; 240/1000, 14525160 + 130734; 240/1000, 14531952 + 130679; 240/1000) |  |
| `long-method-head-own` | 22,358 | 22,363 | +5 | +0.022% | 22360 22348 22358 (4.2 s; others 129731 in 1; serving + others per window; warm/count watch frees: 22232007 + 128169; 240/1000, 22219780 + 128254; 240/1000, 22228609 + 129731; 240/1000) | 22370 22363 22347 (4.0 s; others 129793 in 1; serving + others per window; warm/count watch frees: 22242063 + 128224; 240/1000, 22233418 + 129793; 240/1000, 22219308 + 128144; 240/1000) |  |
| `short-method-head-own` | 15,408 | 15,401 | -7 | -0.045% | 15421 15408 15406 (4.1 s; others 128224 in 1; serving + others per window; warm/count watch frees: 15292927 + 128224; 240/1000, 15279569 + 128143; 240/1000, 15277703 + 128199; 240/1000) | 15413 15400 15401 (4.3 s; others 129977 in 1; serving + others per window; warm/count watch frees: 15284843 + 128224; 240/1000, 15271883 + 128207; 240/1000, 15271342 + 129977; 240/1000) |  |
| `post-long-many-fields-own` (per connection) | 44,708 | 44,719 | +11 | +0.025% | 44703 44708 44716 (5.2 s; others 153331 in 1; serving + others per window; warm/count watch frees: 44549573 + 153318; 240/1000, 44555176 + 153319; 240/1000, 44562677 + 153331; 240/1000) | 44719 44720 44704 (5.1 s; others 153338 in 1; serving + others per window; warm/count watch frees: 44566329 + 153073; 240/1000, 44566792 + 153338; 240/1000, 44550433 + 153295; 240/1000) |  |
| `post-long-method-byte-own` (per connection) | 44,696 | 44,711 | +15 | +0.034% | 44738 44696 44684 (5.1 s; others 153295 in 1; serving + others per window; warm/count watch frees: 44584908 + 153130; 240/1000, 44543073 + 153147; 240/1000, 44530923 + 153295; 240/1000) | 44719 44711 44696 (5.1 s; others 153240 in 1; serving + others per window; warm/count watch frees: 44565769 + 153130; 240/1000, 44557430 + 153209; 240/1000, 44542873 + 153240; 240/1000) |  |
| `many-request-fields-own` | 32,472 | 32,467 | -5 | -0.015% | 32481 32472 32458 (4.2 s; others 137803 in 1; serving + others per window; warm/count watch frees: 32349747 + 130848; 240/1000, 32333923 + 137803; 240/1000, 32326943 + 130734; 240/1000) | 32467 32467 32477 (4.2 s; others 137651 in 1; serving + others per window; warm/count watch frees: 32336453 + 130792; 240/1000, 32329819 + 137596; 240/1000, 32339169 + 137651; 240/1000) |  |
| `json-compressed-own` | 101,640 | 101,459 | -181 | -0.178% | 101640 101640 101639 (0.9 s; others 0 in 1) | 101459 101459 101460 (0.8 s; others 0 in 1) |  |
| `get-handed-own` | 13,082 | 12,902 | -180 | -1.376% | 13082 13082 13082 (0.7 s; others 0 in 1) | 12902 12902 12902 (0.7 s; others 0 in 1) |  |
| `get-10-log-own` | 17,338 | 17,158 | -180 | -1.038% | 17338 17338 17338 (0.7 s; others 0 in 1) | 17158 17158 17158 (0.7 s; others 0 in 1) |  |
| `reset-own` | 23,520 | 23,249 | -271 | -1.152% | 23523 23520 23338 (3.0 s; others 152992 in 1; serving + others per window; warm/count watch frees: 23371053 + 152111; 240/1000, 23366842 + 152962; 240/1000, 23185252 + 152992; 240/1000) | 23176 23337 23249 (3.0 s; others 152963 in 1; serving + others per window; warm/count watch frees: 23024062 + 152148; 240/1000, 23185806 + 151524; 240/1000, 23096176 + 152963; 240/1000) |  |
| `unsendable-head-own` | 16,676 | 16,479 | -197 | -1.181% | 16696 16676 16665 (1.9 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16565998 + 130413; 240/1000, 16545282 + 130413; 240/1000, 16535143 + 130210; 240/1000) | 16486 16479 16475 (1.8 s; others 130413 in 1; serving + others per window; warm/count watch frees: 16355926 + 130413; 240/1000, 16348101 + 130413; 240/1000, 16344981 + 130210; 240/1000) |  |
| `quiet-timeout-own` | 29,444 | 29,356 | -88 | -0.299% | 29458 29444 29433 (7.1 s; others 307727 in 1; serving + others per window; warm/count watch frees: 29150417 + 307727; 240/1000, 29136591 + 307352; 240/1000, 29125491 + 307183; 240/1000) | 29385 29356 29351 (7.2 s; others 309741 in 1; serving + others per window; warm/count watch frees: 29074905 + 309741; 240/1000, 29048480 + 307318; 240/1000, 29044423 + 306510; 240/1000) |  |
| `quiet-timeout-10-own` | 26,216 | 26,123 | -93 | -0.355% | 26222 26216 26203 (7.1 s; others 307347 in 1; serving + others per window; warm/count watch frees: 25915138 + 307347; 240/1000, 25909270 + 306923; 240/1000, 25895678 + 307181; 240/1000) | 26130 26123 26119 (7.2 s; others 309164 in 1; serving + others per window; warm/count watch frees: 25821232 + 309164; 240/1000, 25813733 + 309001; 240/1000, 25811658 + 307050; 240/1000) |  |
| `idle-feed-own` | 33,931 | 33,750 | -181 | -0.533% | 33932 33931 33930 (3.9 s; others 136990 in 1; serving + others per window; warm/count watch frees: 33795313 + 136990; 240/1000, 33794476 + 136882; 240/1000, 33793892 + 136181; 240/1000) | 33751 33750 33749 (3.8 s; others 136952 in 1; serving + others per window; warm/count watch frees: 33614538 + 136952; 240/1000, 33613777 + 136214; 240/1000, 33613120 + 135913; 240/1000) |  |
| `half-close-reply-own` | 28,845 | 28,844 | -1 | -0.003% | 28861 28845 28628 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 28730530 + 130334; 240/1000, 28715144 + 130344; 240/1000, 28498036 + 130345; 240/1000) | 28862 28844 28762 (2.2 s; others 130345 in 1; serving + others per window; warm/count watch frees: 28731473 + 130334; 240/1000, 28713806 + 130335; 240/1000, 28632112 + 130345; 240/1000) |  |
| `abandoned-upload-cap-own` | 26,117 | 26,135 | +18 | +0.069% | 26118 26117 26117 (task only; thread totals for context; 9.3 s; others 387528 in 1; serving + others per window; warm/count watch frees: 38578071 + 387223; 240/1000, 38535228 + 387465; 240/1000, 38524715 + 387528; 240/1000) | 26134 26135 26135 (task only; thread totals for context; 9.3 s; others 389040 in 1; serving + others per window; warm/count watch frees: 38609854 + 388818; 240/1000, 38568202 + 389040; 240/1000, 38555250 + 388065; 240/1000) |  |
| `closing-drain-own` | 26,027 | 25,988 | -39 | -0.150% | 26037 26027 25798 (1.9 s; others 130335 in 1; serving + others per window; warm/count watch frees: 25906502 + 130334; 240/1000, 25896318 + 130335; 240/1000, 25667317 + 130335; 240/1000) | 25988 26045 25926 (2.1 s; others 130345 in 1; serving + others per window; warm/count watch frees: 25858043 + 130335; 240/1000, 25914808 + 130345; 240/1000, 25795260 + 130345; 240/1000) |  |
| `body-reset-own` | 42,969 | 42,972 | +3 | +0.007% | 42971 42969 42968 (5.6 s; others 127138 in 1; serving + others per window; warm/count watch frees: 42844135 + 127138; 240/1000, 42842150 + 126371; 240/1000, 42842016 + 126241; 240/1000) | 42972 42972 42972 (5.4 s; others 126289 in 1; serving + others per window; warm/count watch frees: 42846076 + 126270; 240/1000, 42845848 + 126289; 240/1000, 42846060 + 126240; 240/1000) |  |
| `stalled-offer-own` (per connection) | 125,492 | 125,477 | -15 | -0.012% | 125534 125492 125478 (2.4 s; others 152795 in 1; serving + others per window; warm/count watch frees: 125382369 + 151368; 240/1000, 125339181 + 152795; 240/1000, 125327435 + 150999; 240/1000) | 125520 125477 125461 (2.5 s; others 152795 in 1; serving + others per window; warm/count watch frees: 125368810 + 151379; 240/1000, 125324035 + 152795; 240/1000, 125310362 + 150999; 240/1000) |  |
| `text-planned` | 8,699 | 8,520 | -179 | -2.058% | 8699 8699 8699 (0.7 s; others 0 in 1) | 8520 8520 8519 (0.7 s; others 0 in 1) |  |
| `text-planned-cookie` | 9,033 | 8,853 | -180 | -1.993% | 9033 9033 9033 (0.7 s; others 0 in 1) | 8853 8853 8853 (0.6 s; others 0 in 1) |  |
| `words-deadline` | 10,397 | 10,278 | -119 | -1.145% | 10397 10397 10397 (0.6 s; others 0 in 1) | 10278 10278 10278 (0.6 s; others 0 in 1) |  |
| `words-compression` | 9,119 | 8,939 | -180 | -1.974% | 9119 9119 9119 (0.6 s; others 0 in 1) | 8939 8939 8939 (0.6 s; others 0 in 1) |  |
| `words-origins` | 8,699 | 8,520 | -179 | -2.058% | 8699 8699 8699 (0.7 s; others 0 in 1) | 8519 8520 8520 (0.7 s; others 0 in 1) |  |
| `words-error-pages` | 13,897 | 13,717 | -180 | -1.295% | 13897 13897 13897 (0.6 s; others 0 in 1) | 13717 13717 13717 (0.6 s; others 0 in 1) |  |
| `pipeline`, 16 at a time | 6,236 | 6,228 | -8 | -0.128% | 6236 6236 6238 (0.6 s; others 0 in 1) | 6228 6228 6228 (0.6 s; others 0 in 1) |  |
| `get`, 16 at a time | 10,647 | 10,641 | -6 | -0.056% | 10644 10648 10647 (0.6 s; others 0 in 1) | 10641 10641 10641 (0.7 s; others 0 in 1) |  |
| `unstaged`, 16 at a time | 7,521 | 7,508 | -13 | -0.173% | 7519 7521 7521 (0.7 s; others 0 in 1) | 7511 7507 7508 (0.7 s; others 0 in 1) |  |
| `text`, 16 at a time | 11,719 | 11,709 | -10 | -0.085% | 11718 11720 11719 (0.6 s; others 0 in 1) | 11711 11709 11709 (0.7 s; others 0 in 1) |  |
| `pipeline-own`, 16 at a time | 6,238 | 6,227 | -11 | -0.176% | 6238 6238 6236 (0.6 s; others 0 in 1) | 6226 6227 6228 (0.6 s; others 0 in 1) |  |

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
| after one request | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,137,792) | 30,698,400 (31,141,888) 30,698,400 (31,141,888) 30,698,400 (31,137,792) |  |
| after three of a browser's requests | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,196,928) 34,698,400 (35,201,024) 34,698,400 (35,201,024) | 34,698,400 (35,201,024) 34,698,400 (35,196,928) 34,698,400 (35,196,928) |  |
| before any byte | 21,343,072 | 21,347,168 | +4,096 | +0.02% | 16,384 | 21,343,072 (8,818,688) 21,343,072 (8,818,688) 21,347,168 (8,802,304) | 21,343,072 (8,810,496) 21,347,168 (8,798,208) 21,347,168 (8,822,784) |  |
| after one request, own_http1 on | 30,698,400 | 30,698,400 | 0 | 0.00% | 16,384 | 30,698,400 (31,137,792) 30,698,400 (31,141,888) 30,698,400 (31,141,888) | 30,698,400 (31,141,888) 30,698,400 (31,137,792) 30,698,400 (31,141,888) |  |
| after three of a browser's requests, own_http1 on | 34,698,400 | 34,698,400 | 0 | 0.00% | 16,384 | 34,698,400 (35,201,024) 34,698,400 (35,201,024) 34,698,400 (35,201,024) | 34,698,400 (35,196,928) 34,698,400 (35,196,928) 34,698,400 (35,201,024) |  |
| before any byte, own_http1 on | 21,347,168 | 21,347,168 | 0 | 0.00% | 16,384 | 21,355,360 (8,810,496) 21,347,168 (8,798,208) 21,347,168 (8,822,784) | 21,347,168 (8,814,592) 21,347,168 (8,826,880) 21,343,072 (8,814,592) |  |

Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):

```text
base, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10002432 before, 41140224 after, 31137792 grown, in 4096-byte pages)
base, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10076160 before, 41218048 after, 31141888 grown, in 4096-byte pages)
base, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10350592 before, 41488384 after, 31137792 grown, in 4096-byte pages)
head, after one request, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10084352 before, 41226240 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 10182656 before, 41324544 after, 31141888 grown, in 4096-byte pages)
head, after one request, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline, from 1 address; 9863168 before, 41000960 after, 31137792 grown, in 4096-byte pages)
base, after three of a browser's requests, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10076160 before, 45273088 after, 35196928 grown, in 4096-byte pages)
base, after three of a browser's requests, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10518528 before, 45719552 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10170368 before, 45371392 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10145792 before, 45346816 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 9789440 before, 44986368 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, run 3: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser, from 1 address; 10240000 before, 45436928 after, 35196928 grown, in 4096-byte pages)
base, before any byte, run 1: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10240000 before, 19058688 after, 8818688 grown, in 4096-byte pages)
base, before any byte, run 2: 21343072 live bytes; resident 1764 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10264576 before, 19083264 after, 8818688 grown, in 4096-byte pages)
base, before any byte, run 3: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10412032 before, 19214336 after, 8802304 grown, in 4096-byte pages)
head, before any byte, run 1: 21343072 live bytes; resident 1762 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9699328 before, 18509824 after, 8810496 grown, in 4096-byte pages)
head, before any byte, run 2: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 9613312 before, 18411520 after, 8798208 grown, in 4096-byte pages)
head, before any byte, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline, from 1 address; 10174464 before, 18997248 after, 8822784 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10006528 before, 41144320 after, 31137792 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10522624 before, 41664512 after, 31141888 grown, in 4096-byte pages)
base, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10231808 before, 41373696 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 1: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 10088448 before, 41230336 after, 31141888 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 2: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9728000 before, 40865792 after, 31137792 grown, in 4096-byte pages)
head, after one request, own_http1 on, run 3: 30698400 live bytes; resident 6228 bytes a connection (5000 that answered 1 pipeline-own, from 1 address; 9920512 before, 41062400 after, 31141888 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10190848 before, 45391872 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10096640 before, 45297664 after, 35201024 grown, in 4096-byte pages)
base, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10289152 before, 45490176 after, 35201024 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 1: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10215424 before, 45412352 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 2: 34698400 live bytes; resident 7039 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10240000 before, 45436928 after, 35196928 grown, in 4096-byte pages)
head, after three of a browser's requests, own_http1 on, run 3: 34698400 live bytes; resident 7040 bytes a connection (5000 that answered 3 get-browser-own, from 1 address; 10010624 before, 45211648 after, 35201024 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 1: 21355360 live bytes; resident 1762 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10498048 before, 19308544 after, 8810496 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1760 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10088448 before, 18886656 after, 8798208 grown, in 4096-byte pages)
base, before any byte, own_http1 on, run 3: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 10240000 before, 19062784 after, 8822784 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 1: 21347168 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9908224 before, 18722816 after, 8814592 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 2: 21347168 live bytes; resident 1765 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9777152 before, 18604032 after, 8826880 grown, in 4096-byte pages)
head, before any byte, own_http1 on, run 3: 21343072 live bytes; resident 1763 bytes a connection (5000 that sent nothing to the probe for pipeline-own, from 1 address; 9785344 before, 18599936 after, 8814592 grown, in 4096-byte pages)
```
