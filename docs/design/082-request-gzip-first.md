# <a id="choice-request-gzip-first"></a>**A body compressed as it is sent is zstd, then gzip, then Brotli where the client's weights tie, up to 16 KiB, and zstd, then Brotli, then gzip past it; its gzip is Corten's own level 1, in safe Rust, with one coder a thread; stored forms stay Brotli first.**

[Back to the design index](../design.md#choices)

A page, a patch or JSON made for one request goes out in the coding the client
ranks highest (its q-values), and among codings it ranks the same, in the server's order: zstd
1, gzip 1, Brotli 1 for a body up to 16 KiB, and zstd 1, Brotli 1, gzip 1 past it. That gzip is
made by `compress/deflate.rs`, a deflate encoder that follows libdeflate's level 1 (libdeflate
1.27, MIT, whose notice the file keeps) and writes the same bytes, with no `unsafe` and no new
dependency (its CRC-32 is flate2's, which `crc32fast` already computes for flate2). Each thread
that gzips makes one coder at its first such answer and keeps it for its life, with up to
64 KiB of output space; its match table holds positions that keep counting from one answer to
the next, so it is not cleared for each answer, and an earlier answer's positions are always
past the window and never read, so nothing carries from one answer to the next. An answer made
while the thread's coder is in use (none is, today), or a body past 1 GiB, falls back to
flate2's gzip 1. Stored forms are unchanged: the runtime and assets are Brotli 11 and gzip 9,
held JSON Brotli 9 and gzip 9, both by flate2 for gzip, and Brotli first for a client that
takes both. A stream stays zstd or flate2's gzip 3 ([Choice 32](032-stream-coding.md)), since
this coder compresses only a whole body in one buffer.

Before this Choice the order was zstd, Brotli, gzip at every length, with flate2's gzip. What
changes is the answer to a client that offers gzip and Brotli at one weight and zstd at none or
a lower one, for a body up to 16 KiB: Safari before 26.3 and Playwright's WebKit over HTTPS
(`gzip, deflate, br`, or `deflate, gzip, br` on Windows), an HTTP client that sends both, and
every request that comes through CloudFront with gzip and Brotli both on in its cache policy
from a viewer that names both: CloudFront then sends the app `Accept-Encoding: br,gzip`, without
the viewer's other values or weights (a viewer that names one of them is sent that one alone)
([cache policies, Compression
support](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/cache-key-understand-cache-policy.html#cache-policy-compressed-objects)),
so behind it every current browser's page up to 16 KiB, since every one names both, now leaves
the app as gzip where it was Brotli 1, and a longer one is Brotli 1 as before. A client that
sends gzip without Brotli, or ranks gzip higher, gets this gzip in place of flate2's at every
length. Chrome, Edge, Firefox and Safari from 26.3 send zstd and still get zstd from an app they
reach directly; a client that takes only Brotli, or ranks it above gzip, still gets Brotli 1.
An app built with `compress-rust` has no zstd, so to those browsers it sends what this Choice
sends a client that offers gzip and Brotli alike ([Choice 83](083-compress-rust.md)).

The probe, the sweep, the load scripts, their outputs and their SHA-256 digests are kept under
the tag `evidence/request-gzip-rust`, whose history also holds the prototype and coder commits
named below. The program that pins the seeded answers' digest to libdeflate's, and the
Request Cost kit's readings of the coder at `ebbf6e5f98` against main `f739eadf1d`, are kept
under the tag `evidence/request-gzip-rust-2`.

Measured codec by codec on one Linux x86-64 host (a probe built with fat LTO, one thread's CPU
time over 3,000 calls a round on one pinned CPU, the codecs' order turned each round, the
median of the rounds; nine rounds on HttpArena's three JSON answers of 4,190, 6,707 and 8,397
bytes, five on card-market's item page of 9,804 bytes; bytes the mean of the three answers;
miniz_oxide's as raw deflate in a gzip frame, `fdeflate`'s with zlib's frame, 12 bytes shorter
than gzip's). The host was also running other builds: on the JSON one to four of each codec's
nine rounds (six of `libflate`'s) were more than 1% from its median, the slowest up to 37.6%
above it, and on the item page at most one of five (three of `libflate`'s, up to 8.2%); the
medians are what the table gives. Corten's gzip is called as `compress.rs` calls it. Three rows
are not: Brotli 1 is the stock `brotli::CompressorWriter`, as `compress.rs` writes a body past
16 KiB, where a body up to 16 KiB goes through `compress.rs`'s kept scratch and one finishing
call (`small_brotli`), which this probe did not time; and flate2's deflate on `miniz_oxide`
and on `zlib-rs` keep one compressor a thread and reset it each call, where `compress.rs`'s
flate2 gzip makes a new encoder for each body. So the Brotli 1 row is the stock path's CPU, and
`small_brotli`'s, the one a client that takes only Brotli gets up to 16 KiB, may be lower:

| Codec | JSON answers: bytes, µs | Item page: bytes, µs |
|---|---|---|
| Brotli 1 (`brotli` 9.1.3) | 1,505, 13.18 | 2,473, 20.19 |
| Corten's gzip 1 (this Choice) | 1,380, 8.96 | 2,310, 12.54 |
| libdeflate's gzip 1 (`libdeflater` 1.27.1, C, not a dependency) | 1,380, 8.48 | 2,310, 11.51 |
| flate2's deflate 1 (`miniz_oxide` 0.9.1) | 1,645, 10.41 | 2,608, 14.10 |
| flate2's deflate 2 (`miniz_oxide` 0.9.1) | 1,451, 17.58 | 2,340, 25.59 |
| flate2's gzip 1 on `zlib-rs` 0.6.8 | 1,769, 6.54 | 2,918, 10.44 |
| flate2's gzip 2 on `zlib-rs` 0.6.8 | 1,436, 13.75 | 2,379, 20.41 |
| `fdeflate` 0.3.7, its one level | 9,555, 3.45 | 14,632, 5.28 |
| `libflate` 2.3.2 | 1,590, 113.40 | 2,469, 174.71 |
| `yazi` 0.2.2 at its best speed (raw deflate in a gzip frame) | 1,640, 17.48 | 2,461, 23.96 |
| `deflate` 1.0.0 at its fast level, unmaintained (as `yazi`) | 1,639, 18.07 | 2,461, 25.06 |

The last two rows are from a later run of the same probe, in which Brotli 1, libdeflate and
this gzip each measured 0.0% to 0.8% below the table's figures, and every round of every codec
was within 1% of its median.

Corten's gzip 1 wrote the same bytes as libdeflate's level 1 on all 22,601 inputs it was
checked on (every length from 0 to 4,096 of noise, repeating text, runs, the bodies' text and
zeros; the fifteen bodies here whole and cut at the block limits from 1 KiB to 128 KiB; noise,
repeating text, runs and one byte repeated from 64 KiB to 3 MiB; text past 1 MiB; 2,000 bodies
built from a fixed seed of noise, text, runs and copies at every distance), and flate2's
decoder read each back to its input; `compress.rs`'s tests repeat the
lengths up to 4,096, bodies past 1 MiB and 600 seeded bodies against flate2's decoder on every
run, pin the CRC-32 and length of those 600 answers to libdeflate 1.27's level 1 on the same
bodies, start the coder's positions again at the edge of `u32::MAX`, and write a stored block
after a coded one at every count of bits left waiting. On the four bodies above (4,190 to
9,804 bytes) it took 5.7% (JSON) and 8.9% (item page) more CPU than libdeflate's at the same
bytes, and as a codec alone 32% to 38% less than the stock Brotli 1 writer, which is not the
path these bodies took before (`small_brotli`, not timed), so no gain in a request's CPU is
read from it.

Sizes by length, against Brotli 1: the bodies of the sweep in
[#1971 Compress a request's small body with gzip by libdeflate for a client without zstd](https://github.com/corten-run/corten/pull/1971)
(kept under the tag `evidence/request-gzip-1971`; card-market's pages made again from today's
tree, and HttpArena's current 12,482-byte dataset in place of the 13,298-byte one it had), twelve
bodies cut from 1 KB up, 161 in all, of which seven are counted twice: the item page's cuts
from 1 KiB to 8 KiB are the same bytes as the long item page's, so 154 are distinct. Up to
16 KiB gzip was smaller on 99 of 103 distinct bodies, by 0.5% to 10.1%, and
larger on four, all cut from card-market's smoke fixture (8 to 16 KiB, by 2.8% to 11.6%). Past
16 KiB it was larger on 23 of 51, by up to 30.5% (a body that repeats, as a list does, gains
most from Brotli's longer window), and smaller on the rest, by up to 7.4%. Since its bytes are
libdeflate's, #1971's own sweep reads the same. A limit of 8 KiB would give Brotli the 28 other
cuts past 8 KiB and up to 16 KiB, of ten bodies, where gzip was 4.3% to 10.1% smaller, to win
back three of the smoke fixture's four (its 8 KiB cut, 2.8% larger, would stay gzip); a limit
past 16 KiB would let through the 20 KB bodies that are up to 30.5% larger. So the limit stays
at 16 KiB.

Measured under load: HttpArena's `json-comp` requests (`GET /json/{25,40,50}`, offering gzip
and Brotli, not zstd), its Corten entry built with features `json` and `compress` from main
`9a14402477` (base), from the libdeflate prototype at `f8e993fc45`, and from this change at
`c013c3c4f4`, each server in a container on four logical CPUs (two cores), `gcannon` on
sixteen others of the same host with 512 connections of 25 requests each, 3 s of warm-up and
10 s counted, the server's CPU read from its cgroup; five rounds, the builds' order turned each
round. The host was running other work throughout: the load averages kept with the evidence
read 27.3, 36.5 and 33.6 just before the rounds and 8.9, 17.3 and 25.0 just after them, and
none was read during them; and the base's own rounds ranged from 851,670 to 1,222,824
responses, so these readings are wide. Per round, against base:

| Reading | Base | libdeflate | This gzip | This gzip against base: median, range |
|---|---|---|---|---|
| Responses in 10 s, median | 1,037,464 | 1,559,609 | 1,513,629 | +26.6%, +5.7% to +77.7% |
| Server CPU a response, median | 39.13 µs | 25.79 µs | 26.65 µs | -20.8%, -6.3% to -43.5% |

The run kept each round's responses and CPU, not its answers. The three answers' bytes, by
the probe on the base's answers, are 1,084, 1,554 and 1,876 as Brotli 1 and 1,012, 1,421 and
1,708 as this gzip and libdeflate's, 8.3% fewer in all. Against the
libdeflate prototype this gzip's CPU a response was +3.2% at the median (+0.2% to +11.4%),
within what code placement alone moves a Brotli answer's cycles
([#2337 A Brotli answer's cycles spread 4.6% across placements on two CPU models, so no change to that path can be read under the placement rule](https://github.com/corten-run/corten/issues/2337)),
so the load run cannot tell the two apart; against the base the median, -20.8%, is far past
that spread, but one round of five, -6.3%, is only 1.7 points past it, and the codec figures
above, not this run, carry the size of the gain. Base wrote these answers, all under 16 KiB,
through `small_brotli`, the path this change replaces for them, which the probe did not time;
so the load run reads no gain over that path. The placement reading below does.

Measured across placements: the declared reading of this change at `9480ab38dd` against main
`438f3c461b`
([result](https://github.com/corten-run/corten/pull/3226#issuecomment-7676318199)), on one
fresh host at one visible CPU, user plus kernel cycles a request, the change's median and its
upper bound at K placements of four recorded pairs. On the four workloads whose answers went
from `small_brotli`'s Brotli 1 to this gzip 1 (gzip and Brotli offered at one weight, no
zstd; JSON of 1,447 and 16,371 bytes and text of 1,513 and 16,340 bytes decoded;
[Choice 72](072-placement-runs.md)'s `brotli` class, K = 80), the change read -19.91% (bound
-19.76%) on the small JSON, -20.80% (-19.67%) on the large, -23.77% (-23.68%) on the small
text and -23.26% (-23.16%) on the large: each establishes the declared 2% reduction, with
every A/A resolved. A client offering gzip alone, now sent this gzip in place of flate2's on
the 16,340-byte text, read -11.52% (bound -10.83%; `ordinary` class, K = 23), a margin pass
with no benefit declared for it. The zstd (-0.09%, bound +0.25%) and identity (+0.12%, bound
+0.52%) controls passed the +2% margin, so those answers are unchanged within it. The
catalog's page and JSON were inside the band, not decided. These are fewer cycles on that
host and probe, not lower latency, and say nothing of other sizes, offers, worker counts or
TLS. Neither build had main's planned reads
([#3136 Plan buffered text and JSON reads when the client offers compression](https://github.com/corten-run/corten/pull/3136)),
so each JSON and text gate above was read as an ordinary-path request. A planned read now
takes the same order, its one-byte winner settled by the body's length
([Choice 28](028-fixed-stages.md)), and calls the same `encode(.., Level::Fast)`, so the
saving is expected to carry to it, but no cycle reading has run on that path. Request Cost's
planned JSON (`json-compressed-own`, 2,791 bytes of 50 near-identical rows) is one body this
gzip makes larger: 210 bytes against Brotli 1's 184 (+14.1%).

What it costs: about 840 lines of safe Rust to own (`compress/deflate.rs`, the libdeflate
notice included), which must stay valid deflate for every input; the tests above decode every
answer they make. Each thread that gzips holds one coder, 339,840 bytes as glibc counts it
(`mallinfo2` around `Gzip::new`), most of it a match table of 32-bit positions that is not
cleared between answers (only when positions near `u32::MAX`; each answer takes its length
and 32 KiB more, so for bodies of 1 to 16 KiB every 87,000 to 127,000 answers on one thread,
estimated from the code), and up to 64 KiB of output space. Not
chosen: libdeflate through `libdeflater` and `libdeflate-sys` (Apache-2.0, libdeflate's C MIT),
5% to 8% cheaper at the same bytes, but C compiled into every build with the feature by `cc`
and `unsafe` behind the binding (Value 6); flate2 on its pure-Rust `zlib-rs` backend, which at
level 1 costs less than every row above save `fdeflate` but is 17.5% larger than Brotli 1 on
the JSON answers, and at
level 2 is smaller but costs more than Brotli 1, so no level of it is both smaller and
cheaper, which is what lets gzip take a tie; flate2's default backend, larger than Brotli 1 at
level 1 and costlier at 2; `fdeflate`, made for PNG's fast path, six to seven times larger on
these bodies; `libflate`, about 8.6 times Brotli 1's CPU; gzip at every length, as the
prototype before this Choice sent it, which is up to 30.5% larger past 16 KiB; and a C Brotli
encoder, which keeps Brotli's bytes and was not measured.

Stands on: measured (codec bytes and one thread's CPU time on four bodies, nine or five rounds,
one host under other load; byte identity with libdeflate on 22,601 inputs; sizes on 161 cut
bodies, 154 distinct, one pass, bytes fixed by the encoders; rate and CPU a response under load,
five interleaved rounds on that host; cycles a request across placements, the declared reading
of `9480ab38dd` against `438f3c461b` on one fresh host, four `brotli`-class gates at K = 80 and
three `ordinary` at K = 23; the coder's memory, one call); platform (Chrome, Edge,
Firefox and Safari from 26.3 send zstd, and Playwright's WebKit sends gzip and Brotli without
it; CloudFront sends the app `br,gzip` with both compressions on when the viewer names both);
bet (pages, patches and JSON compressed per request are mostly under 16 KiB, where gzip 1 is the
smaller; a body that cuts like the smoke fixture between 8 and 16 KiB is rare enough that its 3%
to 12% does not show); value (bytes and CPU at the user's end, Value 1, without a C dependency,
Value 6, at 5% to 9% of the codec's CPU and a deflate encoder to own).

Revisit when: a maintained pure-Rust deflate is as small as this gzip 1 at no more CPU on these
bodies, so Corten can drop its own; zstd reaches every client that matters, so the gzip path
is no longer taken (Safari before 26.3 and Playwright's WebKit gone, CloudFront or its peers
pass zstd on); a Brotli 1 encoder matches this gzip's CPU at its bytes; pages compressed per
request past 16 KiB are shown to take Brotli's CPU where gzip's bytes would do, or ones under
it shown larger as gzip by enough that its bytes show at the user's end; libdeflate's level 1
changes in a way this coder should follow; or CloudFront stops rewriting the field.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a loopback HTTPS navigation and `fetch` offered zstd in Chromium and Firefox. WebKit
offered `gzip, deflate, br` over HTTPS and `gzip, deflate` over HTTP;
2026-12-12, the codecs, the sizes and the coder's memory with `brotli` 9.1.3,
`libdeflater` 1.27.1, `miniz_oxide` 0.9.1, `zlib-rs` 0.6.8, `fdeflate` 0.3.7, `libflate` 2.3.2,
`yazi` 0.2.2 and `deflate` 1.0.0, on the coder at `c013c3c4f4`; 2026-12-12, the load on base
`9a14402477`, the prototype `f8e993fc45` and `c013c3c4f4`; 2026-12-12, CloudFront's
cache-policy documentation as it read that day, against `compress.rs` at `c013c3c4f4`;
2026-12-12, CloudFront's Compression support section read again for which viewers it sends
`br,gzip` for, against `compress.rs` at `ebbf6e5f98`; 2026-12-12, the codec rounds, the sweep's
cuts and the load readings read again from the tag `evidence/request-gzip-rust` (commit
`5d138140a0`); 2026-12-12, the pinned digest of the 600 seeded answers
with `libdeflater` 1.27.1, against the coder at `ebbf6e5f98`; 2026-12-12, that base
`9a14402477` wrote Brotli 1 up to 16 KiB through `small_brotli`, read from its `compress.rs`;
2026-12-13, the placement reading of `9480ab38dd` against `438f3c461b`, read from its posted
result.
