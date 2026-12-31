# <a id="choice-compress-rust"></a>**libzstd stays the zstd coder; `compress-rust` builds without C.**

[Back to the design index](../design.md#choices)

`compress` keeps zstd from libzstd (`zstd-sys`, which compiles libzstd's C sources unless it
finds a system libzstd), with Brotli and gzip, and the starter keeps `compress`. An app that
must build with no C compiler (a cross build, a C-less image or CI) changes the word to
`compress-rust`: the same module, coders and levels without zstd, all Rust (`brotli`, and
`flate2` on `miniz_oxide`, and Corten's own gzip). Such a build has no zstd coding at all
(`Coding::Zstd` exists only with `compress`) and reads an offered `zstd` as a coding it does
not know, so negotiation, `Vary` and the browser-line fast path are otherwise unchanged: a
browser that offers `gzip, deflate, br, zstd` gets gzip 1 for a page up to 16 KiB and
Brotli 1 past it ([Choice 82](082-request-gzip-first.md)) and gzip 3 for a stream
([Choice 32](032-stream-coding.md)), and a zstd-only offer gets the body as it is. `compress`
turns `compress-rust` on, so naming both, or a dependency that names `compress`, is
`compress` with zstd; nothing on the wire of an app that names `compress` changes. No header
or format of Corten's own is added ([Rule 10](../design.md#rule-standard-formats) asks for no Choice); this records why the default
keeps C.

Not chosen: (a) a pure-Rust zstd crate as the coder: `ruzstd` has one encoder level and no
flush that keeps a frame open, so a stream could send only one frame an event; `mzstd` writes
libzstd 1.6.0's bytes but doubles a clean build and counts about +31% codec instructions a
page. (b) zstd out of `compress`, so the starter builds without C: every zstd browser would
pay the bytes and CPU below for a build-time saving the starter's Dockerfile already has.
(d) a port of zstd level 1 into Corten, as `deflate` was: an estimated 4,000 to 6,000 lines
of entropy coding Corten would own, with `mzstd`, a faithful safe port, as the measured
proxy for what it would reach.

Stands on: measured (in [#3268 A Corten app needs a C compiler only for zstd: four ways to remove it, measured, and a pure-Rust compress-rust feature recommended](https://github.com/corten-run/corten/issues/3268),
on one shared 16-core Linux host in `rust:1-trixie`: a clean release build of the starter
at `51c4113a13`, three runs each on 8 CPUs, 17.0 s compiling zstd, 14.1 s linking the system
libzstd, 13.9 s without zstd, and two each on 2 CPUs, 40.5 and 44.6 s against 35.8 and
32.4 s; `mzstd` added 15 s, compiling for 19.8 s on the critical path; codec only, one coder a
thread, card-market's 500 item pages: zstd 1 2,207.6 bytes and 229,174 instructions a page,
Brotli 1 2,378.4 and 705,313, Corten's own gzip 1 (the coder of
[Choice 82](082-request-gzip-first.md), which `51c4113a13` does not have, measured beside them) 2,224.9 and 333,211, `mzstd`
the same bytes as zstd and 301,367; a stream event of a 40-row redraw, 10,000 events, zstd 1
33,952 instructions and gzip 3 187,697; the Request Cost kit's `page-browser`, three windows
of 1,000 requests, medians: 786 bytes in zstd and 209,130 instructions a request at
`51c4113a13`, 1,238 bytes in Brotli and 619,659 on it with zstd left out; with Corten's own
gzip, 787 bytes in zstd and 209,225 at `9480ab38dd`, 1,144 bytes in gzip and 343,173 on it
with zstd left out; 20 allocations each; with `CC=false`, and under `cargo check` for three targets
with no cross C toolchain, the starter failed in `zstd-sys` and one without zstd built);
platform (`zstd-sys` is the starter's one C build: `cargo tree -i cc` on a fresh starter
shows only that path on six targets; `ruzstd` 0.9.1 encodes only `Fastest`; `mzstd` 0.2.17
first released in October 2026, 19 releases in six weeks from one publisher; Chromium,
Firefox and Safari over HTTPS offer zstd); value (performance at the user's end before
developer convenience: an app that names `compress` keeps zstd, Values order).

Revisit when: a pure-Rust zstd encoder, a crate or a port into Corten, writes libzstd's
level-1 bytes, streams with a flush that keeps the window, counts within the Request Cost
budget on `page-browser` and within a few percent a stream event, and builds faster than
`zstd-sys`: make it the zstd coder and drop `compress-rust`'s reason; `mzstd`, or another,
has a year of releases from more than one maintainer and builds in a few seconds: measure it
again; browsers stop offering zstd; or the starter's Dockerfile stops linking the system
libzstd.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), Chromium and Firefox still offered zstd over HTTPS and WebKit did not;
2026-12-13, the builds, codec counts and kit counts above at `51c4113a13`,
except Corten's own gzip, whose codec counts are the coder [Choice 82](082-request-gzip-first.md) added and whose kit counts are at
`9480ab38dd`, with zstd 0.14.5 (`zstd-sys` 2.2.0+zstd.1.6.0), brotli 9.1.5 and flate2 1.1.11 on
miniz_oxide 0.9.1 as a fresh starter resolved them, `mzstd` 0.2.17, `ruzstd` 0.9.1 and
rustc 1.100.1.
