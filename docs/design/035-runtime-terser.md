# <a id="choice-runtime-terser"></a>**The runtime and its modules are minified by esbuild and then by terser.**

[Back to the design index](../design.md#choices)

Every page of every app loads the runtime, so its bytes are paid on each first
visit. esbuild bundles each file (the runtime takes in `on.js`), lowers it to ES2022 and
minifies it, as before; terser, a development dependency of the repository's tooling that no
app installs, minifies that output again, compressing in two passes and renaming the module's
top-level names. The runtime on `21f9fab3`, as built (banner included), is 40,988 bytes
against 41,093, 14,318 with gzip (level 9) against 14,851, and 12,955 with brotli (level 11)
against 13,487: 3.6% less with gzip and 3.9% less with brotli, as Corten serves it, and 0.3%
less uncompressed. The saving is terser's renaming: on `c65c10ec`, without it, 495 of the 529
bytes it saved with gzip came back. Not chosen (measured on `c65c10ec`): esbuild's minifier
alone (above); terser on esbuild's unminified bundle instead (14,373 bytes with gzip and
13,015 with brotli, and 41,468 uncompressed, 477 more than before); terser renaming without
compressing (43 bytes more with gzip, 35 with brotli); one pass (12 and 6 bytes more); a third
pass (the same bytes as two).

Stands on: measured (each built file before and after on `21f9fab3`, one build each, the
build being deterministic: the runtime 105 bytes less uncompressed, 533 with gzip and 532
with brotli; `view.js` 20, 75 and 60 less; `format.js` 11, 8 and 18 less; `upload.js` and
`keys.js` within 11 bytes either way, `upload.js` 1 byte more uncompressed and `keys.js` 1
more with gzip; on `c65c10ec` the runtime was 107, 529 and 478 less); measured (the browser
smoke tests on the built files of `10cd394d`, one run each, in the engines each runs: the
watchlist, also under `corten dev`, card-market, ui-gallery, seller-desk, deck-builder and its
preview, auction-room and listings-feed all passed; an earlier build, terser over the
unminified bundle, failed one Firefox check that fails under load without it, the feed's
reconnect timing, [#1102 The watchlist smoke's Firefox feed backoff check fails under load: a 2 s wait measured over 6 s against a 3.5 s bound](https://github.com/corten-run/corten/issues/1102));
value (fewer bytes on every page, Values 1, for a dependency of the tooling only, Values 6).

Revisit when: esbuild's minifier comes within 1% of the two after compression, so one tool
does it and terser goes; or terser's output fails a smoke test in a supported engine that
esbuild's alone passes.

Last checked: 2026-11-22, terser 5.51.4 with esbuild 0.28.2 on `a0eeeacca` builds every file in
`crates/corten/js/dist/` byte for byte as 5.51.3 does there (`git status` clean after
`npm run build:js`), the release dropping only source maps from terser's own package;
2026-11-20, terser 5.51.3 with esbuild 0.28.2 on `3efd3266d` builds all eight
files byte for byte as 5.51.2 does there (the same SHA-256 each), so the move changes no
shipped byte, and the build gives terser no input source map, so 5.51.3's source-map change
does not apply; 2026-11-10, sizes on `21f9fab3` with esbuild 0.28.2
and terser 5.51.2, and the smoke tests on `10cd394d` (and CI's on this change).
